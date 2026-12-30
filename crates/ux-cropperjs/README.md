<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Cropper.js

Private workspace crate: a port of `symfony/ux-cropperjs` v3.9.1 (`e4bc7b49`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The PHP side of the package is ported: the `CropperType` form type, the
`Crop` model and its `Cropper` factory, the bundle, its configuration and
its extension. The package's built JavaScript and CSS (`assets/dist`) and
`assets/package.json` are copied unchanged.

The package crops images with intervention/image. The port follows
intervention/image 4.4.3 (the release `composer install` picks) with its
GD driver, through a stand-in for the part the package uses
(`intervention::image_manager`, `intervention::gd`) on the
[`image`](https://crates.io/crates/image),
[`gif`](https://crates.io/crates/gif) and
[`webp`](https://crates.io/crates/webp) crates.

## Features

| Feature | Default | What it does |
|---|---|---|
| `webp-lossy` | yes | WebP images with the quality of the call, made by libwebp (C code, which `cargo` compiles). Without it, each WebP image is lossless. |
| `avif` | no | AVIF images (`ravif`, in Rust). It is large, so it is off. |

## An image driver of the program

A type that implements `DriverInterface` and `ImageInterface`
(`intervention::image_manager`) can do the image work, for example with
`ImageMagick` or libvips. `DriverObject::value()` makes it a service, and
the configuration `cropperjs.driver_service` names that service.
`tests/custom_driver_test.rs` is a complete example.

```rust
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_ux_cropperjs::form::cropper_type::CropperType;

assert_eq!("cropper", CropperType.get_block_prefix());
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `Crop`: `getCroppedImage()` and `getCroppedThumbnail()` (decode the file, crop by the `x`/`y`/`width`/`height` options, scale down to the maximum size, turn clockwise by `rotate`, encode by the file extension and quality), `getOptions()`, `setOptions()`, `setDefaultOptions()`, `setCroppedMaxSize()`; `Cropper::createCrop()` | `src/Model/Crop.php`, `src/Factory/Cropper.php`, `src/Factory/CropperInterface.php`, `src/Intervention/InterventionImage.php` | CropTest (17, GD driver) |
| `CropperType`: the hidden `options` child with the Stimulus controller, the public URL and the JSON cropper.js options; the `cropperjs` class and no `data-controller` on the compound form's view; the `public_url` (required, a string), `cropper_options`, `label` and `data_class` (`Crop`) options; the `cropper` block prefix, rendered by twig-bridge's form themes | `src/Form/CropperType.php` | CropperTypeTest (4) |
| The images of the GD driver: the frames that it reads (animated GIF: disposal, delays, loops), crop, scale down and turn of each frame, and the encoders with their quality and errors | intervention/image 4.4.3 with intervention/gif 5.0.5 | `images_recorded.rs`: the images that PHP makes (`scripts/record.sh cropperjs-images`); `custom_driver_test.rs` |
| `Configuration` (`driver`: `gd`, `imagick` or `vips`, `gd` by default; `driver_service`); `CropperjsExtension`: `load()` (`form.cropper`, `cropper.image_manager` made by `ImageManager::usingDriver()` of the driver class or service, `cropper`, the `CropperInterface` alias; the vips driver refused without intervention/image-driver-vips), `prepend()` (the package's `assets/dist` as `@symfony/ux-cropperjs`, with `AssetMapperBundle` or FrameworkBundle's `Resources/config/asset_mapper.php`); `CropperjsBundle`; the run-time services of a booted container (`dependency_injection::service_objects`) | `src/DependencyInjection/Configuration.php`, `src/DependencyInjection/CropperjsExtension.php`, `src/CropperjsBundle.php` | ConfigurationTest (3; 5 cases); CropperjsExtensionTest (5); CropperjsExtensionAssetMapperTest (3; 4 cases); CropperjsBundleTest `testBootKernel` (3 kernels); `kernel_recorded` (the compiled containers of upstream's `EmptyAppKernel`, `FrameworkAppKernel` and `TwigAppKernel` equal PHP's) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| CropperjsExtensionTest `testLegacy*` (3) | run on intervention/image 2 only, skipped on 4 | n/a | the port follows intervention/image 4 |
| Image drivers | GD, Imagick (with its extension), vips (with intervention/image-driver-vips), or a custom `DriverInterface` service | GD, or a custom driver service in Rust; the Imagick driver throws intervention/image's `MissingDependencyException` (its extension is not loaded) | the image work is Rust code, not a PHP extension |
| Pixels | libgd resamples (`imagecopyresampled()`) and turns (`imagerotate()`) | the same sizes, crop region and direction; an unscaled image and an image turned by a multiple of 90 degrees are equal; a scaled image differs by at most 3 of 255 in a channel; a freely turned image is the same but for single pixels at an edge | the port calculates the pixels itself, with another rounding |
| Colours of a GIF image | libgd reduces the colours to its palette, also when there are 256 or fewer | the colours stay when there are 256 or fewer, otherwise the `gif` crate selects 256 | the port has no copy of libgd's palette code |
| Encoders | JPEG (quality), PNG, GIF, BMP, WebP (quality) and AVIF (quality), as PHP's libgd was built | the same formats; WebP images are equal to those of PHP; AVIF only with the feature `avif`, and without it the `NotSupportedException` of a GD without AVIF; the bytes of the other formats differ | other encoders than those in libgd |
| AVIF images as the source | read when libgd was built with AVIF | an error, as from a GD without AVIF | the `image` crate reads AVIF only with the C library dav1d |
| `Crop` as form data | `setOptions()` and `setDefaultOptions()` return `$this` | `CropObject::call_method()` returns `null` for them | a `PhpObject` method cannot return its own object |
| Twig `ExpressionExtension` in the test kernel | twig-bridge's `ExpressionExtension` (symfony/expression-language is installed) | a stand-in without the `expression()` function, which no template of the tests calls | symfony-rs has no constructor of it |
| The bundle's path | `dirname(__DIR__)` of the installed package | `vendor://symfony/ux-cropperjs` | the port has no package directory on disk |

## Crate choice

`image` (decoding and encoding): the maintained, pure-Rust standard for
these formats (`imageproc`, `fast_image_resize` and `photon-rs` build on
it or need SIMD/native code). Its default features are off.

`gif` (all frames of a GIF image, with their disposal and delay): the
crate that `image` uses. `image` itself does not give the disposal method
and the number of loops.

`webp` (lossy WebP) was compared with these crates:

| Crate | For | Against |
|---|---|---|
| `webp` (MIT or Apache) | libwebp, the library in PHP's GD: equal images | compiles C code |
| `webp-lossy`, `webp-rust` | Rust only | other images than PHP; new, with few users |
| `zenwebp` | Rust only | the AGPL licence |

AVIF uses the `avif` feature of `image` (`ravif`, `rav1e`: Rust, BSD). The
other choice, libavif, needs C libraries and their build tools.
