//! Port of `Symfony\UX\Icons\Iconify` (internal): fetches icons and icon
//! set metadata from the iconify.design API.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons src/Iconify.php

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::{iter, mem};

use php_value::array::Key;
use php_value::{PhpArray, Value, ops};
use psr_cache::Throwable;
use symfony_cache_contracts::CacheInterface;
use symfony_http_client::{
    HttpClient, HttpClientInterface, NativeHttpClient, Response, ResponseStream, ScopingHttpClient,
};

use crate::exception::{Error, IconNotFoundException, from_throwable, to_throwable};
use crate::icon::Icon;
use crate::icon_factory::{IconFactory, SVG_NAMESPACE};

/// `Iconify::API_ENDPOINT`.
pub const API_ENDPOINT: &str = "https://api.iconify.design";

/// The URL must be 500 chars max (iconify limit): -39 chars for
/// `https://api.iconify.design/XXX.json?icons=`, and a safe margin.
const MAX_ICONS_QUERY_LENGTH: usize = 400;

/// Iconify's default icon width and height:
/// <https://github.com/iconify/iconify/blob/00cc144b040b838bd86474ab83f0e50e6c6a12a1/packages/utils/src/icon/defaults.ts#L23-L30>.
const DEFAULT_ICON_WIDTH: i64 = 16;
const DEFAULT_ICON_HEIGHT: i64 = 16;

/// `$this->httpClient ?? HttpClient::create()`: the given client, or a
/// native one.
#[derive(Debug)]
pub enum IconifyClient<C> {
    /// The client given to the constructor.
    Given(C),
    /// `HttpClient::create()`.
    Native(NativeHttpClient),
}

impl<C: HttpClientInterface> HttpClientInterface for IconifyClient<C> {
    fn request(
        &self,
        method: &str,
        url: &[u8],
        options: PhpArray,
    ) -> symfony_http_client::Result<Response> {
        match self {
            Self::Given(client) => client.request(method, url, options),
            Self::Native(client) => client.request(method, url, options),
        }
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        match self {
            Self::Given(client) => client.stream(responses, timeout),
            Self::Native(client) => client.stream(responses, timeout),
        }
    }

    fn with_options(&self, options: PhpArray) -> symfony_http_client::Result<Self> {
        Ok(match self {
            Self::Given(client) => Self::Given(client.with_options(options)?),
            Self::Native(client) => Self::Native(client.with_options(options)?),
        })
    }
}

/// `final class Iconify`.
pub struct Iconify<K, C = NativeHttpClient> {
    cache: K,
    icon_factory: IconFactory,
    endpoint: String,
    /// `$httpClient`, until `http()` wraps it.
    http_client: Mutex<Option<C>>,
    max_icons_query_length: usize,
    /// `$http`.
    http: OnceLock<ScopingHttpClient<IconifyClient<C>>>,
    /// `$sets`.
    sets: OnceLock<Value>,
    /// `$pendingIcons`: the responses of the icons `prefix:name`.
    pending_icons: Mutex<HashMap<String, Response>>,
}

impl<K: CacheInterface, C: HttpClientInterface> Iconify<K, C> {
    /// `new Iconify($cache, $iconFactory, $endpoint, $httpClient,
    /// $maxIconsQueryLength)`; `endpoint` is usually [`API_ENDPOINT`].
    pub fn new(
        cache: K,
        icon_factory: IconFactory,
        endpoint: &str,
        http_client: Option<C>,
        max_icons_query_length: Option<usize>,
    ) -> Self {
        Self {
            cache,
            icon_factory,
            endpoint: endpoint.to_owned(),
            http_client: Mutex::new(http_client),
            max_icons_query_length: max_icons_query_length
                .unwrap_or(MAX_ICONS_QUERY_LENGTH)
                .min(MAX_ICONS_QUERY_LENGTH),
            http: OnceLock::new(),
            sets: OnceLock::new(),
            pending_icons: Mutex::new(HashMap::new()),
        }
    }

    /// `metadataFor($prefix)`.
    ///
    /// # Errors
    ///
    /// `\RuntimeException` for a prefix that iconify.design does not
    /// have, and what fetching the sets throws.
    pub fn metadata_for(&self, prefix: &str) -> Result<Value, Error> {
        isset(self.sets()?, &[prefix]).cloned().ok_or_else(|| {
            Error::Runtime(format!(
                "The icon prefix \"{prefix}\" does not exist on iconify.design."
            ))
        })
    }

    /// `prefetchIcon($prefix, $name)`: starts the request of an icon, for
    /// [`Self::fetch_icon`]. Responses are lazy: requests started in a row
    /// run concurrently. Nothing happens for an icon that is pending or a
    /// set that does not exist.
    ///
    /// # Errors
    ///
    /// What fetching the sets and the HTTP client throw.
    pub fn prefetch_icon(&self, prefix: &str, name: &str) -> Result<(), Error> {
        let key = format!("{prefix}:{name}");
        let is_pending = self.pending().contains_key(&key);
        if is_pending || isset(self.sets()?, &[prefix]).is_none() {
            return Ok(());
        }

        let response = self.request_icon(prefix, name)?;
        self.pending().insert(key, response);

        Ok(())
    }

    /// The pending requests, by icon name.
    #[expect(
        clippy::disallowed_methods,
        reason = "each change of the map is one insert or remove, so a poisoned lock holds a whole map"
    )]
    fn pending(&self) -> MutexGuard<'_, HashMap<String, Response>> {
        self.pending_icons
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The request of one icon.
    fn request_icon(&self, prefix: &str, name: &str) -> Result<Response, Error> {
        Ok(self.http()?.request(
            "GET",
            format!("/{prefix}.json?icons={name}").as_bytes(),
            PhpArray::new(),
        )?)
    }

    /// `fetchIcon($prefix, $name)`: the icon of the pending request, or of
    /// a new one.
    ///
    /// # Errors
    ///
    /// `IconNotFoundException` when the set or the icon does not exist or
    /// its body is not valid SVG, and what the HTTP client throws.
    pub fn fetch_icon(&self, prefix: &str, name: &str) -> Result<Icon, Error> {
        let not_found = |name: &str| {
            Error::from(IconNotFoundException::new(format!(
                "The icon \"{prefix}:{name}\" does not exist on iconify.design."
            )))
        };

        let sets = self.sets()?;
        if isset(sets, &[prefix]).is_none() {
            return Err(not_found(name));
        }

        let pending = self.pending().remove(&format!("{prefix}:{name}"));
        let response = match pending {
            Some(response) => response,
            None => self.request_icon(prefix, name)?,
        };

        if response.get_status_code()? != 200 {
            return Err(not_found(name));
        }

        let data = match response.to_array(true) {
            Ok(data) => Value::Array(data),
            Err(e) if e.is_a("Symfony\\Component\\HttpClient\\Exception\\JsonException") => {
                return Err(not_found(name));
            }
            Err(e) => return Err(e.into()),
        };

        let name_arg = name;
        let mut name = Value::from(name);
        if let Some(alias) = isset(&data, &["aliases", &string(&name)?]) {
            name = index(alias, "parent").cloned().unwrap_or(Value::Null);
        }
        let name = string(&name)?;

        let Some(body) = isset(&data, &["icons", &name, "body"]) else {
            return Err(not_found(name_arg));
        };

        let set = isset(sets, &[prefix]);
        let dimension = |key: &str| {
            isset(&data, &["icons", &name, key])
                .or_else(|| isset(&data, &[key]))
                .or_else(|| set.and_then(|set| isset(set, &[key])))
        };
        let height = dimension("height");
        let width = dimension("width");
        let view_box = format!(
            "0 0 {} {}",
            sprintf_s(width.or(height), DEFAULT_ICON_WIDTH)?,
            sprintf_s(height.or(width), DEFAULT_ICON_HEIGHT)?,
        );

        self.icon_factory
            .from_body(&body_string(body)?, view_box_attributes(view_box))
            .map_err(|e| match e {
                e if e.is_runtime() => IconNotFoundException::with_previous(
                    format!(
                        "The icon \"{prefix}:{name_arg}\" from iconify.design is not a valid SVG."
                    ),
                    Some(e),
                )
                .into(),
                e => e,
            })
    }

    /// `fetchIcons($prefix, $names)`: the icons by name, in name order;
    /// icons that do not exist or are not valid SVG are left out.
    ///
    /// # Errors
    ///
    /// `IconNotFoundException` when the set does not exist,
    /// `\InvalidArgumentException` for invalid names or a query that is
    /// too long, and what the HTTP client throws.
    pub fn fetch_icons(&self, prefix: &str, names: &[&str]) -> Result<Vec<(String, Icon)>, Error> {
        let not_found = || {
            Error::from(IconNotFoundException::new(format!(
                "The icon set \"{prefix}\" does not exist on iconify.design."
            )))
        };

        let sets = self.sets()?;
        if isset(sets, &[prefix]).is_none() {
            return Err(not_found());
        }

        // Sort to enforce cache hits
        let mut names: Vec<&str> = names.to_vec();
        names.sort_by(|a, b| ops::compare(&Value::from(*a), &Value::from(*b)));
        let query_string = names.join(",");
        if !is_valid_query(&query_string) {
            return Err(Error::InvalidArgument(format!(
                "Invalid icon names.{query_string}"
            )));
        }

        if MAX_ICONS_QUERY_LENGTH < prefix.len() + query_string.len() {
            return Err(Error::InvalidArgument(
                "The query string is too long.".to_owned(),
            ));
        }

        let mut headers = PhpArray::new();
        headers.insert("Accept", Value::from("application/json"));
        let mut query = PhpArray::new();
        query.insert("icons", Value::from(query_string.to_lowercase()));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("query", Value::Array(query));
        let response =
            self.http()?
                .request("GET", format!("/{prefix}.json").as_bytes(), options)?;

        if response.get_status_code()? != 200 {
            return Err(not_found());
        }

        let data = Value::Array(response.to_array(true)?);
        let set = isset(sets, &[prefix]);
        let dimension =
            |key: &str| isset(&data, &[key]).or_else(|| set.and_then(|s| isset(s, &[key])));

        let mut icons = Vec::new();
        for icon_name in names {
            let parent = isset(&data, &["aliases", icon_name, "parent"])
                .map(string)
                .transpose()?;
            let key = parent.as_deref().unwrap_or(icon_name);
            let Some(icon_data) = isset(&data, &["icons", key]).filter(|d| d.is_truthy()) else {
                continue;
            };

            let height = index(icon_data, "height").or_else(|| dimension("height"));
            let width = index(icon_data, "width").or_else(|| dimension("width"));
            let view_box = format!(
                "0 0 {} {}",
                sprintf_d(width.or(height), DEFAULT_ICON_WIDTH),
                sprintf_d(height.or(width), DEFAULT_ICON_HEIGHT),
            );

            let body = body_string(index(icon_data, "body").unwrap_or(&Value::Null))?;
            match self
                .icon_factory
                .from_body(&body, view_box_attributes(view_box))
            {
                Ok(icon) => icons.push((icon_name.to_owned(), icon)),
                // Skip icons with a malformed body; a missing entry is
                // reported as "not found" by callers.
                Err(e) if e.is_runtime() => {}
                Err(e) => return Err(e),
            }
        }

        Ok(icons)
    }

    /// `hasIconSet($prefix)`.
    ///
    /// # Errors
    ///
    /// What fetching the sets throws.
    pub fn has_icon_set(&self, prefix: &str) -> Result<bool, Error> {
        Ok(isset(self.sets()?, &[prefix]).is_some())
    }

    /// `getIconSets()`.
    ///
    /// # Errors
    ///
    /// What fetching the sets throws.
    pub fn get_icon_sets(&self) -> Result<PhpArray, Error> {
        match self.sets()? {
            Value::Array(sets) => Ok(sets.clone()),
            _ => Ok(PhpArray::new()),
        }
    }

    /// `searchIcons($prefix, $query)`.
    ///
    /// # Errors
    ///
    /// What the HTTP client throws.
    pub fn search_icons(&self, prefix: &str, query: &str) -> Result<PhpArray, Error> {
        let mut parameters = PhpArray::new();
        parameters.insert("query", Value::from(query));
        parameters.insert("prefix", Value::from(prefix));
        let mut options = PhpArray::new();
        options.insert("query", Value::Array(parameters));
        let response = self.http()?.request("GET", b"/search", options)?;

        Ok(response.to_array(true)?)
    }

    /// `chunk($prefix, $names)`: the names in batches that fit in a
    /// query. The errors come when the iteration reaches them, as from
    /// upstream's generator.
    pub fn chunk<'a>(
        &self,
        prefix: &str,
        names: &'a [&'a str],
    ) -> impl Iterator<Item = Result<Vec<String>, Error>> + 'a {
        let prefix_length = prefix.len();
        let prefix_error = (100 < prefix_length)
            .then(|| Error::InvalidArgument(format!("The icon prefix \"{prefix}\" is too long.")));
        let max_length = self.max_icons_query_length.saturating_sub(prefix_length);
        let mut names = names.iter();
        let mut prefix_error = prefix_error;
        let mut failed = false;
        let mut cur_batch: Vec<String> = Vec::new();
        let mut cur_length = 0;

        iter::from_fn(move || {
            if failed {
                return None;
            }
            if let Some(e) = prefix_error.take() {
                failed = true;
                return Some(Err(e));
            }
            for name in names.by_ref() {
                let name_length = name.len();
                if 100 < name_length {
                    failed = true;
                    return Some(Err(Error::InvalidArgument(format!(
                        "The icon name \"{name}\" is too long."
                    ))));
                }
                let mut batch = None;
                if cur_length != 0 && max_length < cur_length + name_length + 1 {
                    batch = Some(mem::take(&mut cur_batch));
                    cur_length = 0;
                }
                cur_length += name_length + 1;
                cur_batch.push((*name).to_owned());
                if batch.is_some() {
                    return batch.map(Ok);
                }
            }
            if cur_length != 0 {
                cur_length = 0;
                return Some(Ok(mem::take(&mut cur_batch)));
            }
            None
        })
    }

    /// `sets()`: the icon sets, from the cache or from `/collections`.
    fn sets(&self) -> Result<&Value, Error> {
        if let Some(sets) = self.sets.get() {
            return Ok(sets);
        }

        let mut callback = |_: &mut K::Item, _: &mut bool| -> Result<Value, Throwable> {
            let fetch = || -> Result<Value, Error> {
                let response = self
                    .http()?
                    .request("GET", b"/collections", PhpArray::new())?;
                Ok(Value::Array(response.to_array(true)?))
            };
            fetch().map_err(to_throwable)
        };
        let value = self
            .cache
            .get(b"iconify-sets", &mut callback, None, &mut PhpArray::new())
            .map_err(|e| from_throwable(&e))?;
        Ok(self.sets.get_or_init(|| value))
    }

    /// `http()`: the client, scoped to the endpoint.
    fn http(&self) -> Result<&ScopingHttpClient<IconifyClient<C>>, Error> {
        if let Some(http) = self.http.get() {
            return Ok(http);
        }

        let given = self
            .http_client
            .lock()
            .map_err(|_| Error::Runtime("The Iconify HTTP client is not available".to_owned()))?
            .take();
        let client = match given {
            Some(client) => IconifyClient::Given(client),
            None => IconifyClient::Native(HttpClient::create(PhpArray::new(), 6, 50)?),
        };
        let http = ScopingHttpClient::for_base_uri(client, &self.endpoint, PhpArray::new(), None)?;

        Ok(self.http.get_or_init(|| http))
    }
}

/// `isset($value[$k1][$k2]...)`: the value, unless a level is missing or
/// the value is null.
fn isset<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().try_fold(value, |value, key| index(value, key))
}

/// `$value[$key] ?? null` on an array.
fn index<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Array(array) => array
            .get(&Key::from_bytes(key.as_bytes()))
            .filter(|v| !matches!(v, Value::Null)),
        _ => None,
    }
}

/// `(string) $value`, for an array key.
fn string(value: &Value) -> Result<String, Error> {
    ops::to_string(value)
        .map(|s| s.to_string_lossy().into_owned())
        .map_err(|e| Error::Thrown {
            class: e.class.clone(),
            message: e.message.to_string_lossy().into_owned(),
            runtime: false,
        })
}

/// The `string $body` argument of `IconFactory::fromBody()`.
fn body_string(body: &Value) -> Result<String, Error> {
    body.to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
        .ok_or_else(|| Error::Thrown {
            class: "TypeError".to_owned(),
            message: format!(
                "Symfony\\UX\\Icons\\IconFactory::fromBody(): Argument #1 ($body) must be of type string, {} given",
                body.value_name()
            ),
            runtime: false,
        })
}

/// `sprintf('%s', $value ?? $default)`.
fn sprintf_s(value: Option<&Value>, default: i64) -> Result<String, Error> {
    value.map_or_else(|| Ok(default.to_string()), string)
}

/// `sprintf('%d', $value ?? $default)`.
fn sprintf_d(value: Option<&Value>, default: i64) -> i64 {
    value.map_or(default, ops::to_int)
}

/// `['xmlns' => IconFactory::SVG_NAMESPACE, 'viewBox' => $viewBox]`.
fn view_box_attributes(view_box: String) -> PhpArray {
    let mut attributes = PhpArray::new();
    attributes.insert("xmlns", Value::from(SVG_NAMESPACE));
    attributes.insert("viewBox", Value::from(view_box));
    attributes
}

/// `preg_match('#^[a-z0-9-,]+$#', $queryString)`: `$` also matches
/// before a final newline.
fn is_valid_query(query: &str) -> bool {
    !query.is_empty()
        && query
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b',')
}

/// What the commands call on an `Iconify`, as a trait object.
///
/// A command takes any `Iconify` (its cache pool and HTTP client are type
/// parameters). `chunk()` gives its batches as a list, each error where
/// the iteration reaches it.
pub trait IconifyInterface: Send + Sync {
    /// [`Iconify::metadata_for`].
    ///
    /// # Errors
    ///
    /// As [`Iconify::metadata_for`].
    fn metadata_for(&self, prefix: &str) -> Result<Value, Error>;

    /// [`Iconify::prefetch_icon`].
    ///
    /// # Errors
    ///
    /// As [`Iconify::prefetch_icon`].
    fn prefetch_icon(&self, prefix: &str, name: &str) -> Result<(), Error>;

    /// [`Iconify::fetch_icon`].
    ///
    /// # Errors
    ///
    /// As [`Iconify::fetch_icon`].
    fn fetch_icon(&self, prefix: &str, name: &str) -> Result<Icon, Error>;

    /// [`Iconify::fetch_icons`].
    ///
    /// # Errors
    ///
    /// As [`Iconify::fetch_icons`].
    fn fetch_icons(&self, prefix: &str, names: &[&str]) -> Result<Vec<(String, Icon)>, Error>;

    /// [`Iconify::has_icon_set`].
    ///
    /// # Errors
    ///
    /// As [`Iconify::has_icon_set`].
    fn has_icon_set(&self, prefix: &str) -> Result<bool, Error>;

    /// [`Iconify::get_icon_sets`].
    ///
    /// # Errors
    ///
    /// As [`Iconify::get_icon_sets`].
    fn get_icon_sets(&self) -> Result<PhpArray, Error>;

    /// [`Iconify::search_icons`].
    ///
    /// # Errors
    ///
    /// As [`Iconify::search_icons`].
    fn search_icons(&self, prefix: &str, query: &str) -> Result<PhpArray, Error>;

    /// [`Iconify::chunk`], collected.
    fn chunk(&self, prefix: &str, names: &[&str]) -> Vec<Result<Vec<String>, Error>>;
}

impl<K: CacheInterface, C: HttpClientInterface> IconifyInterface for Iconify<K, C> {
    fn metadata_for(&self, prefix: &str) -> Result<Value, Error> {
        Self::metadata_for(self, prefix)
    }

    fn prefetch_icon(&self, prefix: &str, name: &str) -> Result<(), Error> {
        Self::prefetch_icon(self, prefix, name)
    }

    fn fetch_icon(&self, prefix: &str, name: &str) -> Result<Icon, Error> {
        Self::fetch_icon(self, prefix, name)
    }

    fn fetch_icons(&self, prefix: &str, names: &[&str]) -> Result<Vec<(String, Icon)>, Error> {
        Self::fetch_icons(self, prefix, names)
    }

    fn has_icon_set(&self, prefix: &str) -> Result<bool, Error> {
        Self::has_icon_set(self, prefix)
    }

    fn get_icon_sets(&self) -> Result<PhpArray, Error> {
        Self::get_icon_sets(self)
    }

    fn search_icons(&self, prefix: &str, query: &str) -> Result<PhpArray, Error> {
        Self::search_icons(self, prefix, query)
    }

    fn chunk(&self, prefix: &str, names: &[&str]) -> Vec<Result<Vec<String>, Error>> {
        Self::chunk(self, prefix, names).collect()
    }
}
