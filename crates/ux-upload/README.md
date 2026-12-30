<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Upload

Private workspace crate: a port of `symfony/ux-upload` v3.9.1 (`8f64aa59`).
MIT; Symfony source and tests copyright Fabien Potencier. The files of
`assets/`, `templates/` and `translations/` are copied unchanged from the
package.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

`UploadType` is a form field that sends a file before the form is submitted,
in chunks when the file is large. The form gets an `UploadedFile`.

## Why the package is ported

Rust has other servers for uploads in chunks (tus-protocol, fileloft,
meteoritus, chunked-uploader). They have other protocols, most of them tus,
and no connection with a form. The JavaScript controller of the package has
its own protocol with signed URLs, so this crate ports the PHP classes. An
application that is moved keeps its pages and its JavaScript.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `Uploader`: direct uploads, chunks, resume, integrity, gzip, limits for each owner, events | `src/Uploader.php`, `src/UploaderInterface.php`, `src/Event/*.php` | UploaderTest, UploadEventsTest, ConcurrentChunkWriteTest |
| Storages: `LocalStorage`, `InMemoryStorage`, `FlysystemStorage` | `src/Storage/*.php` | Storage\*Test |
| `UploadController` and its routes: init, chunk, complete, resume, remove, direct upload; the status codes and messages of the errors | `src/Controller/*.php`, `src/Routing/*.php`, `config/routes.php` | UploadControllerTest; Functional\UploadOverHttpTest and UploadSecurityTest send requests to a test application |
| Signed tokens, form policies and upload contexts | `src/Token/*.php`, `src/Policy/*.php`, `src/Security/*.php`, `src/Url/*.php` | Token\*Test, Policy\*Test, Security\*Test, Url\*Test |
| `UploadType` and its form theme, with the themes for Bootstrap and Tailwind | `src/Form/UploadType.php`, `templates/*.twig` | UploadTypeTest, FileTypeReplacementTest, FormThemeRenderingTest; six fields have the HTML that PHP recorded |
| `UploadedFile`: a file of HttpFoundation whose content is read when it is necessary | `src/Upload/*.php` | Upload\*Test |
| `FileValidationListener`: size, type and content of the assembled file | `src/EventListener/*.php` | FileValidationListenerTest |
| `ux-upload:cleanup` | `src/Command/*.php` | CleanupCommandTest |
| `ComponentWithUploadTrait` and `#[UploadTarget]` (feature `live-component`) | `src/LiveComponent/**/*.php` | LiveComponent\*Test |
| `UXUploadBundle`: the configuration and the services | `src/UXUploadBundle.php`, `config/*.php` | UXUploadBundleExtensionTest, MissingOptionalDependencyTest; `bundle_recorded.rs` compares the reference of the configuration and the service definitions with those that PHP recorded (`scripts/record.sh upload-kernel`) |
| The catalogues | `translations/*.xlf` | TranslationCatalogTest, with the messages that PHP recorded |

Nothing outside this table is claimed. 322 of the 340 PHP tests are ported.
The other 18 do not apply: 15 replace a native PHP function, one replaces the
`Filesystem` class, and two test a condition that the Rust types exclude
(`parity/symfony/ux-upload.tsv`).

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| Flysystem | the service is a `League\Flysystem\FilesystemOperator`; without the package, the configuration gives the error `league/flysystem is not installed` | the service is a value of the trait `FilesystemOperator` of this crate (`filesystem_value()`), so this error does not occur | league/flysystem is not ported; an application can put a crate such as `object_store` behind the trait |
| Content that a storage returns | a string or a stream; for another type, an exception | an enum of the two | Rust types |
| Message when a submitted form file cannot be opened | the message of `SplFileObject`, with the PHP warning | a shorter message of the same exception class | no PHP warnings |
| Type of a file from its content | libmagic of the `fileinfo` extension | the crate `pure-magic`; some binary data gets a different type (symfony-rs issue 723) | no libmagic |
| Answer of `UploadController` | a `JsonResponse` object | a `Response` with the same status, headers and content | the class name is not kept |
