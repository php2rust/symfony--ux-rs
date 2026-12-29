<?php
// What symfony/ux-cropperjs's Crop makes of images with the GD driver of
// intervention/image: the frames of animated GIF images, and WebP and AVIF
// images. It needs GD:
//
//   docker compose -f oracle/compose.yaml run --rm gd \
//     oracle/recorders/cropperjs_images.php > crates/ux-cropperjs/tests/data/images.json
//
// (scripts/record.sh cropperjs-images)

declare(strict_types=1);

use Intervention\Gif\Builder;
use Intervention\Gif\Decoder;
use Intervention\Gif\DisposalMethod;
use Intervention\Image\Drivers\Gd\Driver;
use Intervention\Image\ImageManager;
use Symfony\UX\Cropperjs\Model\Crop;

spl_autoload_register(static function (string $class): void {
    foreach ([
        'Intervention\\Gif\\' => 'intervention/gif/src/',
        'Intervention\\Image\\' => 'intervention/image/src/',
        'Symfony\\UX\\Cropperjs\\' => 'symfony/ux-cropperjs/src/',
    ] as $prefix => $directory) {
        if (str_starts_with($class, $prefix)) {
            $file = dirname(__DIR__, 2).'/upstream/'.$directory.strtr(substr($class, strlen($prefix)), '\\', '/').'.php';
            if (is_file($file)) {
                require $file;
            }
        }
    }
});

/** The bytes that a GD function writes. */
function written(callable $write): string
{
    ob_start();
    $write();

    return ob_get_clean();
}

/**
 * A GIF of `$rectangles`: `[left, top, width, height, [r, g, b], transparent hole, delay, disposal]`.
 */
function gif(int $width, int $height, array $rectangles, ?int $loops): string
{
    $builder = Builder::canvas($width, $height);
    foreach ($rectangles as [$left, $top, $w, $h, $color, $hole, $delay, $disposal]) {
        $image = imagecreate($w, $h);
        imagecolorallocate($image, ...$color);
        imagefilledrectangle($image, 0, 0, 1, 1, imagecolorallocate($image, 255 - $color[0], $color[1], 128));
        if ($hole) {
            $transparent = imagecolorallocate($image, 1, 2, 3);
            imagecolortransparent($image, $transparent);
            imagefilledrectangle($image, 3, 2, 5, 4, $transparent);
        }
        $builder->addFrame(written(static fn () => imagegif($image)), 0, $left, $top);
        $frames = $builder->gifDataStream()->frames();
        $control = end($frames)->graphicControlExtension();
        $control->setDelay($delay);
        $control->setDisposalMethod($disposal);
    }
    if (null !== $loops) {
        $builder->setLoops($loops);
    }

    return $builder->encode();
}

/** The frames of an image: `[width, height, delay, r g b a of each pixel]`. */
function frames(string $binary): array
{
    $image = ImageManager::usingDriver(Driver::class)->decodeBinary($binary);
    $frames = [];
    foreach ($image as $frame) {
        $gd = $frame->native();
        $pixels = '';
        for ($y = 0; $y < imagesy($gd); ++$y) {
            for ($x = 0; $x < imagesx($gd); ++$x) {
                $c = imagecolorsforindex($gd, imagecolorat($gd, $x, $y));
                $pixels .= 127 === $c['alpha']
                    ? "\0\0\0\0"
                    : pack('C4', $c['red'], $c['green'], $c['blue'], 255 - (($c['alpha'] << 1) + ($c['alpha'] >> 6)));
            }
        }
        $frames[] = [imagesx($gd), imagesy($gd), $frame->delay(), base64_encode(gzcompress($pixels, 9))];
    }

    return ['loops' => $image->loops(), 'frames' => $frames];
}

$gradient = imagecreatetruecolor(40, 30);
imagealphablending($gradient, false);
imagesavealpha($gradient, true);
for ($y = 0; $y < 30; ++$y) {
    for ($x = 0; $x < 40; ++$x) {
        imagesetpixel($gradient, $x, $y, imagecolorallocatealpha($gradient, $x * 6, $y * 8, 200 - $x * 2, $x < 20 ? 0 : intdiv($y * 127, 29)));
    }
}
$opaque = imagecreatetruecolor(40, 30);
for ($y = 0; $y < 30; ++$y) {
    for ($x = 0; $x < 40; ++$x) {
        imagesetpixel($opaque, $x, $y, imagecolorallocate($opaque, $x * 6, $y * 8, 200 - $x * 2));
    }
}

$red = [200, 10, 10];
$green = [10, 200, 10];
$blue = [10, 10, 200];
[$none, $keep, $background, $previous] = [DisposalMethod::UNDEFINED, DisposalMethod::NONE, DisposalMethod::BACKGROUND, DisposalMethod::PREVIOUS];
$sources = [
    'animated' => gif(24, 16, [
        [0, 0, 24, 16, $red, false, 29, $keep],
        [4, 3, 10, 8, $green, true, 10, $background],
        [8, 6, 12, 8, $blue, false, 0, $previous],
        [2, 2, 8, 6, $green, false, 100, $none],
        [0, 0, 7, 6, $blue, true, 57, $background],
    ], 0),
    'three_loops' => gif(12, 8, [
        [0, 0, 12, 8, $red, true, 5, $background],
        [0, 0, 12, 8, $blue, false, 6, $background],
    ], 3),
    'one_loop' => gif(12, 8, [
        [2, 1, 8, 6, $red, false, 5, $previous],
        [0, 0, 12, 8, $blue, true, 6, $background],
    ], 1),
    'one_frame' => gif(12, 8, [[0, 0, 12, 8, $red, true, 7, $background]], 0),
    'small_frame' => gif(12, 8, [[2, 1, 8, 6, $green, false, 7, $background]], null),
    'alpha' => written(static fn () => imagepng($gradient)),
    'opaque' => written(static fn () => imagepng($opaque)),
];
$all = ['x' => 0, 'y' => 0, 'width' => null, 'height' => null, 'rotate' => 0];
$cases = [];
foreach (['animated', 'three_loops', 'one_loop', 'one_frame', 'small_frame'] as $source) {
    foreach (['gif', 'png'] as $format) {
        $cases[] = [$source, $all, null, $format, 80];
        $cases[] = [$source, ['x' => 1, 'y' => 2, 'width' => 9, 'height' => 5] + $all, null, $format, 80];
        $cases[] = [$source, ['x' => -3, 'y' => 2, 'width' => 9, 'height' => 5, 'rotate' => 90] + $all, null, $format, 80];
        $cases[] = [$source, ['rotate' => -90] + $all, null, $format, 80];
        $cases[] = [$source, ['rotate' => 180] + $all, null, $format, 80];
        $cases[] = [$source, $all, [6, 6], $format, 80];
        $cases[] = [$source, ['rotate' => 30] + $all, null, $format, 80];
    }
}
$cases[] = ['animated', $all, null, 'webp', 100];
$cases[] = ['alpha', $all, [20, 20], 'png', 80];
foreach (['alpha', 'opaque'] as $source) {
    foreach ([0, 1, 50, 80, 99, 100, -1, 101] as $quality) {
        $cases[] = [$source, $all, null, 'webp', $quality];
        $cases[] = [$source, $all, null, 'avif', $quality];
    }
    $cases[] = [$source, $all, null, 'gif', 80];
    $cases[] = [$source, $all, null, 'jpg', 80];
}

$file = tempnam(sys_get_temp_dir(), 'crop');
$answers = [];
foreach ($cases as [$source, $options, $max, $format, $quality]) {
    file_put_contents($file, $sources[$source]);
    $crop = new Crop(ImageManager::usingDriver(Driver::class), $file);
    $crop->setOptions(json_encode($options));
    if (null !== $max) {
        $crop->setCroppedMaxSize(...$max);
    }
    try {
        $binary = $crop->getCroppedImage($format, $quality);
        $answer = ['image' => frames($binary)];
        if ('webp' === $format) {
            $answer['length'] = strlen($binary);
            $answer['chunks'] = array_values(array_filter(['VP8 ', 'VP8L', 'VP8X', 'ALPH'], static fn (string $chunk): bool => str_contains($binary, $chunk)));
        }
    } catch (Throwable $e) {
        $answer = ['throws' => [$e::class, $e->getMessage()]];
    }
    $answers[] = ['source' => $source, 'options' => $options, 'max' => $max, 'format' => $format, 'quality' => $quality] + $answer;
}

$lines = static fn (array $rows): string => implode(",\n", array_map(static fn (mixed $row): string => json_encode($row, \JSON_THROW_ON_ERROR | \JSON_UNESCAPED_SLASHES), $rows));
$list = [];
foreach ($sources as $name => $binary) {
    $list[] = ['name' => $name, 'binary' => base64_encode($binary), 'image' => frames($binary)];
}
echo "{\"sources\":[\n", $lines($list), "\n],\"cases\":[\n", $lines($answers), "\n]}\n";
