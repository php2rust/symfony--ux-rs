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
(`intervention::image_manager`) on the
[`image`](https://crates.io/crates/image) crate.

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
| `Configuration` (`driver`: `gd`, `imagick` or `vips`, `gd` by default; `driver_service`); `CropperjsExtension`: `load()` (`form.cropper`, `cropper.image_manager` made by `ImageManager::usingDriver()` of the driver class or service, `cropper`, the `CropperInterface` alias; the vips driver refused without intervention/image-driver-vips), `prepend()` (the package's `assets/dist` as `@symfony/ux-cropperjs`, with `AssetMapperBundle` or FrameworkBundle's `Resources/config/asset_mapper.php`); `CropperjsBundle`; the run-time services of a booted container (`dependency_injection::service_objects`) | `src/DependencyInjection/Configuration.php`, `src/DependencyInjection/CropperjsExtension.php`, `src/CropperjsBundle.php` | ConfigurationTest (3; 5 cases); CropperjsExtensionTest (5); CropperjsExtensionAssetMapperTest (3; 4 cases); CropperjsBundleTest `testBootKernel` (3 kernels); `kernel_recorded` (the compiled containers of upstream's `EmptyAppKernel`, `FrameworkAppKernel` and `TwigAppKernel` equal PHP's) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| CropperjsExtensionTest `testLegacy*` (3) | run on intervention/image 2 only, skipped on 4 | n/a | the port follows intervention/image 4 |
| Image drivers | GD, Imagick (with its extension), vips (with intervention/image-driver-vips), or a custom `DriverInterface` service | GD only; the Imagick driver throws intervention/image's `MissingDependencyException` (its extension is not loaded); a custom driver service must be the GD driver | the image work is Rust code, not a PHP extension |
| Pixels | libgd resamples (`imagecopyresampled()`) and turns (`imagerotate()`) | the `image` crate's triangle filter for scaling; a bilinear turn for angles that are not a multiple of 90 degrees (multiples of 90 move the pixels exactly, as libgd does) | the sizes, the crop region and the direction are the same; the pixel values of a scaled or freely turned image can differ slightly |
| Encoders | JPEG (quality), PNG, GIF, BMP, WebP (quality, lossy) and AVIF, as PHP's libgd was built | JPEG (quality), PNG, GIF, BMP, WebP (lossless); AVIF throws `NotSupportedException` | the `image` crate has no lossy WebP or AVIF encoder without native libraries |
| Animated GIF | intervention/gif decodes every frame | the first frame | the stand-in has one frame |
| `Crop` as form data | `setOptions()` and `setDefaultOptions()` return `$this` | `CropObject::call_method()` returns `null` for them | a `PhpObject` method cannot return its own object |
| Twig `ExpressionExtension` in the test kernel | twig-bridge's `ExpressionExtension` (symfony/expression-language is installed) | a stand-in without the `expression()` function, which no template of the tests calls | symfony-rs has no constructor of it |
| The bundle's path | `dirname(__DIR__)` of the installed package | `vendor://symfony/ux-cropperjs` | the port has no package directory on disk |

## Crate choice

`image` (decoding, encoding, resizing): searched crates.io for image
processing; `image` is the maintained, pure-Rust standard for these
formats (`imageproc`, `fast_image_resize` and `photon-rs` build on it or
need SIMD/native code). Its default features are off; only the BMP, GIF,
JPEG, PNG and WebP codecs are on.
