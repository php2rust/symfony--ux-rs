//! Port of tests/Unit/IconifyTest.php.
//!
//! Upstream: symfony/ux-icons tests/Unit/IconifyTest.php

use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_cache::NullAdapter;
use symfony_http_client::{
    FactoryItem, JsonMockResponse, MockHttpClient, ResponseFactory, Returned,
};
use symfony_ux_icons::exception::Error;
use symfony_ux_icons::icon::Icon;
use symfony_ux_icons::icon_factory::IconFactory;
use symfony_ux_icons::iconify::Iconify;

use crate::fixture;

/// `new JsonMockResponse($data, $info)`.
pub fn json(data: PhpArray, info: PhpArray) -> FactoryItem {
    JsonMockResponse::new(&Value::Array(data), info)
        .unwrap()
        .into()
}

/// [`json`], for a response factory's callback.
pub fn returned(data: PhpArray) -> Returned {
    JsonMockResponse::new(&Value::Array(data), PhpArray::new())
        .unwrap()
        .into()
}

/// `new MockHttpClient([...$responses])`.
pub fn mock_client(responses: Vec<FactoryItem>) -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::sequence(responses))
}

/// `new Iconify(new NullAdapter(), new IconFactory(), $endpoint,
/// $httpClient, $maxIconsQueryLength)`.
pub fn iconify(
    endpoint: &str,
    client: MockHttpClient,
    max_query_length: Option<usize>,
) -> Iconify<NullAdapter, MockHttpClient> {
    Iconify::new(
        NullAdapter::new(),
        IconFactory::new(),
        endpoint,
        Some(client),
        max_query_length,
    )
}

/// An Iconify on `https://example.com` that answers the sets, then
/// `icons`.
fn iconify_with(sets: PhpArray, icons: PhpArray) -> Iconify<NullAdapter, MockHttpClient> {
    iconify(
        "https://example.com",
        mock_client(vec![
            json(sets, PhpArray::new()),
            json(icons, PhpArray::new()),
        ]),
        None,
    )
}

/// `assertEquals()` on an associative array: the keys in any order.
fn sorted(array: &PhpArray) -> PhpArray {
    let mut array = array.clone();
    array.ksort();
    array
}

fn view_box_attributes(view_box: &str) -> PhpArray {
    php_array!["viewBox" => view_box, "xmlns" => "http://www.w3.org/2000/svg"]
}

fn heart(height: Option<i64>) -> PhpArray {
    let mut heart = php_array!["body" => "<path d=\"M0 0h24v24H0z\" fill=\"none\"/>"];
    if let Some(height) = height {
        heart.insert("height", Value::Int(height));
    }
    heart
}

fn names(icons: &[(String, Icon)]) -> Vec<&str> {
    icons.iter().map(|(name, _)| name.as_str()).collect()
}

#[rstest]
fn testFetchIcon() {
    let iconify = iconify_with(
        php_array!["bi" => PhpArray::new()],
        php_array!["icons" => php_array!["heart" => heart(Some(24))]],
    );

    let icon = iconify.fetch_icon("bi", "heart").unwrap();

    assert_eq!(
        icon.inner_svg(),
        "<path d=\"M0 0h24v24H0z\" fill=\"none\"/>"
    );
    assert_eq!(
        sorted(icon.attributes()),
        sorted(&view_box_attributes("0 0 24 24"))
    );
}

#[rstest]
fn testFetchIconSanitizesBody() {
    let iconify = iconify_with(
        php_array!["bi" => PhpArray::new()],
        php_array!["icons" => php_array!["heart" => php_array!["body" => "<rect onload=\"alert(document.cookie)\"/>", "height" => 24]]],
    );

    assert_eq!(
        "<rect></rect>",
        iconify.fetch_icon("bi", "heart").unwrap().inner_svg()
    );
}

#[rstest]
fn testFetchIconsSanitizesBody() {
    let iconify = iconify_with(
        php_array!["bi" => PhpArray::new()],
        php_array!["icons" => php_array!["heart" => php_array!["body" => "<script>alert(1)</script><path d=\"M0 0\"/>", "height" => 24]]],
    );

    let icons = iconify.fetch_icons("bi", &["heart"]).unwrap();

    assert_eq!("<path d=\"M0 0\"></path>", icons[0].1.inner_svg());
}

#[rstest]
fn testFetchIconThrowsNotFoundWhenBodyIsInvalid() {
    let iconify = iconify_with(
        php_array!["bi" => PhpArray::new()],
        php_array!["icons" => php_array!["heart" => php_array!["body" => "<g><path d=\"z\"></g>", "height" => 24]]],
    );

    let error = iconify.fetch_icon("bi", "heart").unwrap_err();

    assert!(matches!(error, Error::IconNotFound(_)));
}

#[rstest]
fn testFetchIconsSkipsIconsWithInvalidBody() {
    let iconify = iconify_with(
        php_array!["bi" => PhpArray::new()],
        php_array!["icons" => php_array![
            "good" => php_array!["body" => "<path d=\"M0 0\"/>", "height" => 24],
            "bad" => php_array!["body" => "<g><path d=\"z\"></g>", "height" => 24],
        ]],
    );

    let icons = iconify.fetch_icons("bi", &["good", "bad"]).unwrap();

    assert!(names(&icons).contains(&"good"));
    assert!(!names(&icons).contains(&"bad"));
}

#[rstest]
fn testFetchIconByAlias() {
    let iconify = iconify_with(
        php_array!["bi" => PhpArray::new()],
        php_array![
            "aliases" => php_array!["foo" => php_array!["parent" => "bar"]],
            "icons" => php_array!["bar" => heart(Some(24))],
        ],
    );

    let icon = iconify.fetch_icon("bi", "foo").unwrap();

    assert_eq!(
        icon.inner_svg(),
        "<path d=\"M0 0h24v24H0z\" fill=\"none\"/>"
    );
    assert_eq!(
        sorted(icon.attributes()),
        sorted(&view_box_attributes("0 0 24 24"))
    );
}

#[rstest]
fn testFetchIconThrowsWhenIconSetDoesNotExists() {
    let iconify = iconify(
        "https://example.com",
        MockHttpClient::with_factory(ResponseFactory::response(json(
            PhpArray::new(),
            PhpArray::new(),
        ))),
        None,
    );

    let error = iconify.fetch_icon("bi", "heart").unwrap_err();

    assert!(matches!(error, Error::IconNotFound(_)));
    assert_eq!(
        "The icon \"bi:heart\" does not exist on iconify.design.",
        error.message()
    );
}

#[rstest]
fn testFetchIconUsesIconsetViewBoxHeight() {
    let iconify = iconify_with(
        php_array!["bi" => php_array!["height" => 17]],
        php_array!["icons" => php_array!["heart" => heart(None)]],
    );

    let icon = iconify.fetch_icon("bi", "heart").unwrap();

    assert_eq!(
        Some(&Value::from("0 0 17 17")),
        icon.attributes().get(&"viewBox".into())
    );
}

#[rstest]
fn testFetchIconSetsDefaultViewBoxTo16() {
    let iconify = iconify_with(
        php_array!["bi" => PhpArray::new()],
        php_array!["icons" => php_array!["heart" => heart(None)]],
    );

    let icon = iconify.fetch_icon("bi", "heart").unwrap();

    assert_eq!(
        Some(&Value::from("0 0 16 16")),
        icon.attributes().get(&"viewBox".into())
    );
}

#[rstest]
fn testFetchIconThrowsWhenStatusCodeNot200() {
    let iconify = iconify(
        "https://example.com",
        mock_client(vec![
            json(php_array!["bi" => PhpArray::new()], PhpArray::new()),
            json(PhpArray::new(), php_array!["http_code" => 404]),
        ]),
        None,
    );

    let error = iconify.fetch_icon("bi", "heart").unwrap_err();

    assert!(matches!(error, Error::IconNotFound(_)));
    assert_eq!(
        "The icon \"bi:heart\" does not exist on iconify.design.",
        error.message()
    );
}

#[rstest]
fn testFetchIcons() {
    let iconify = iconify_with(
        php_array!["bi" => PhpArray::new()],
        php_array!["icons" => php_array!["heart" => heart(Some(17)), "bar" => heart(Some(17))]],
    );

    let icons = iconify.fetch_icons("bi", &["heart", "bar"]).unwrap();

    assert_eq!(2, icons.len());
    assert_eq!(vec!["bar", "heart"], names(&icons));
}

#[rstest]
fn testFetchIconsByAliases() {
    let iconify = iconify_with(
        php_array!["mdi" => PhpArray::new()],
        php_array![
            "aliases" => php_array![
                "capsule" => php_array!["parent" => "pill"],
                "sign" => php_array!["parent" => "draw"],
            ],
            "icons" => php_array!["pill" => heart(None), "glasses" => heart(None), "draw" => heart(None)],
        ],
    );

    let icons = iconify
        .fetch_icons("mdi", &["capsule", "sign", "glasses"])
        .unwrap();

    assert_eq!(3, icons.len());
    assert_eq!(vec!["capsule", "glasses", "sign"], names(&icons));
}

#[rstest]
fn testFetchIconsThrowsWithInvalidIconNames() {
    let iconify = iconify(
        "https://example.com",
        mock_client(vec![json(
            php_array!["bi" => PhpArray::new()],
            PhpArray::new(),
        )]),
        None,
    );

    let error = iconify.fetch_icons("bi", &["à", "foo"]).unwrap_err();

    assert!(matches!(error, Error::InvalidArgument(_)));
}

#[rstest]
fn testFetchIconsThrowsWithTooManyIcons() {
    let iconify = iconify(
        "https://example.com",
        mock_client(vec![json(
            php_array!["bi" => PhpArray::new()],
            PhpArray::new(),
        )]),
        None,
    );

    let error = iconify.fetch_icons("bi", &["1234567890"; 50]).unwrap_err();

    assert!(matches!(error, Error::InvalidArgument(_)));
}

#[rstest]
fn testGetMetadata() {
    let response_file = fixture("iconify/collections.json");
    let client = MockHttpClient::with_factory(ResponseFactory::response(
        JsonMockResponse::from_file(response_file.to_str().unwrap().as_bytes(), PhpArray::new())
            .unwrap(),
    ));
    let iconify = iconify("https://localhost", client, None);

    let metadata = iconify.metadata_for("fa6-solid").unwrap();
    let Value::Array(metadata) = metadata else {
        panic!("the metadata is not an array");
    };
    assert_eq!(
        Some(&Value::from("Font Awesome Solid")),
        metadata.get(&"name".into())
    );
}

#[rstest]
#[case::no_icon_should_make_no_chunk(10, "ppppp", vec![], vec![])]
#[case::one_icon_should_make_one_chunk(10, "ppppp", vec!["aaaa1"], vec![vec!["aaaa1"]])]
#[case::two_icons_that_should_make_two_chunck(10, "ppppp", vec!["aa1", "aa2"], vec![vec!["aa1"], vec!["aa2"]])]
#[case::three_icons_that_should_make_two_chunck(15, "ppppp", vec!["aaa1", "aaa2", "aaa3"], vec![vec!["aaa1", "aaa2"], vec!["aaa3"]])]
#[case::four_icons_that_should_make_two_chunck(15, "ppppp", vec!["aaaaaaaa1", "a2", "a3", "a4"], vec![vec!["aaaaaaaa1"], vec!["a2", "a3", "a4"]])]
fn testChunk(
    #[case] max_query_length: usize,
    #[case] prefix: &str,
    #[case] names: Vec<&str>,
    #[case] chunks: Vec<Vec<&str>>,
) {
    let iconify = iconify(
        "https://example.com",
        mock_client(vec![]),
        Some(max_query_length),
    );

    let actual: Vec<Vec<String>> = iconify
        .chunk(prefix, &names)
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(chunks, actual);
}

#[rstest]
fn testChunkThrowWithIconPrefixTooLong() {
    let iconify = iconify("https://example.com", mock_client(vec![]), None);

    let prefix = format!("p{}", "p".repeat(100));
    let name = "icon";

    // We need to iterate over the iterator to trigger the exception
    let error = iconify
        .chunk(&prefix, &[name])
        .collect::<Result<Vec<_>, _>>()
        .unwrap_err();
    assert_eq!(
        format!("The icon prefix \"{prefix}\" is too long."),
        error.message()
    );
}

#[rstest]
fn testChunkThrowWithIconNameTooLong() {
    let iconify = iconify("https://example.com", mock_client(vec![]), None);

    let prefix = "prefix";
    let name = format!("n{}", "n".repeat(100));

    // We need to iterate over the iterator to trigger the exception
    let error = iconify
        .chunk(prefix, &[name.as_str()])
        .collect::<Result<Vec<_>, _>>()
        .unwrap_err();
    assert_eq!(
        format!("The icon name \"{name}\" is too long."),
        error.message()
    );
}

/// An Iconify whose client counts its requests in `requests`.
fn counting_iconify(
    requests: &'static AtomicUsize,
    icons: PhpArray,
) -> Iconify<NullAdapter, MockHttpClient> {
    let client = MockHttpClient::with_factory(ResponseFactory::callback(move |_, url, _| {
        requests.fetch_add(1, Ordering::SeqCst);
        let is_collections = String::from_utf8_lossy(url).contains("/collections");
        Ok(returned(if is_collections {
            php_array!["bi" => PhpArray::new()]
        } else {
            icons.clone()
        }))
    }));
    iconify("https://example.com", client, None)
}

#[rstest]
fn testPrefetchedIconIsFetchedWithoutASecondRequest() {
    static REQUESTS: AtomicUsize = AtomicUsize::new(0);
    let icon = php_array!["body" => "<path d=\"M0 0h24v24H0z\"/>", "height" => 24];
    let iconify = counting_iconify(
        &REQUESTS,
        php_array!["icons" => php_array!["heart" => icon]],
    );

    iconify.prefetch_icon("bi", "heart").unwrap();
    let requests_after_prefetch = REQUESTS.load(Ordering::SeqCst);
    let icon = iconify.fetch_icon("bi", "heart").unwrap();

    assert_eq!("<path d=\"M0 0h24v24H0z\"/>", icon.inner_svg());
    assert_eq!(
        &php_array!["xmlns" => "http://www.w3.org/2000/svg", "viewBox" => "0 0 24 24"],
        icon.attributes()
    );
    assert_eq!(
        requests_after_prefetch,
        REQUESTS.load(Ordering::SeqCst),
        "fetchIcon() must consume the prefetched response."
    );
}

#[rstest]
fn testPrefetchIgnoresAnUnknownIconSet() {
    static REQUESTS: AtomicUsize = AtomicUsize::new(0);
    let iconify = counting_iconify(&REQUESTS, PhpArray::new());

    iconify.prefetch_icon("not-a-set", "heart").unwrap();

    // only the collections list
    assert_eq!(1, REQUESTS.load(Ordering::SeqCst));
}

#[rstest]
fn testFetchIconsThrowsWithTrailingNewline() {
    let iconify = iconify_with(php_array!["bi" => PhpArray::new()], PhpArray::new());

    let error = iconify.fetch_icons("bi", &["heart\n"]).unwrap_err();

    assert!(matches!(error, Error::InvalidArgument(_)));
}
