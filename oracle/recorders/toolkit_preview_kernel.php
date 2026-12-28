<?php
// symfony/ux-toolkit's tests/Fixtures/PreviewKernel.php, as
// tests/Preview/PreviewWiringTest.php boots it (with the preview of every
// kit, of external kits, without the preview, and without the Tailwind
// bundle), on the install `composer install` gives in the package
// (oracle/toolkit-kernel/composer.json, installed in
// upstream/toolkit-kernel-vendor by scripts/record.sh), with ux-toolkit
// loaded from upstream/symfony.
// (scripts/record.sh toolkit-preview-kernel)
//
// The checkout is mounted read-only, so the package is copied to
// /tmp/ux-toolkit (the kernel's project directory, found from its
// composer.json) and loaded from there.
//
// Records:
// - "versions" and "dev" as lib/twig_app_kernel.php records them;
// - "classes": every class PHP declared once the kernels were booted and
//   the classes of their services were loaded (lib/declared_classes.php).
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor, the
// package ROOT/project, the application ROOT/app.
//
// Output: crates/ux-toolkit/tests/data/preview_kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/toolkit-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Symfony\Component\DependencyInjection\Argument\ArgumentInterface;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Definition;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\UX\Toolkit\Tests\Fixtures\PreviewKernel;

$project = '/tmp/ux-toolkit';
(new Filesystem())->remove($project);
(new Filesystem())->mirror('/work/upstream/symfony/ux-toolkit', $project);
// The fixture as symfony/ux corrected it for AssetMapper 8.2 (commit
// d22eb965, in v3.9): its strict imports are the default in debug mode, and
// the test's app.css imports "tailwindcss", which only Tailwind resolves.
$fixture = $project.'/tests/Fixtures/PreviewKernel.php';
$source = str_replace("['paths' => ['assets/']]", "['paths' => ['assets/'], 'missing_import_mode' => 'warn']", file_get_contents($fixture), $count);
if (1 !== $count) {
    throw new \LogicException('The fixture PreviewKernel.php changed.');
}
(new Filesystem())->dumpFile($fixture, $source);

$namespace = 'Symfony\\UX\\Toolkit';
spl_autoload_register(static function (string $class) use ($project, $namespace): void {
    foreach ([$namespace.'\\Tests\\' => $project.'/tests/', $namespace.'\\' => $project.'/src/'] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});

$app = '/tmp/ux-toolkit-preview-app';
$root = static fn (string $s): string => str_replace([$project, $app, '/work/upstream/toolkit-kernel-vendor/vendor'], ['ROOT/project', 'ROOT/app', 'ROOT/vendor'], $s);

$versions = [];
$dev = [];
foreach (InstalledVersions::getAllRawData() as $data) {
    foreach ($data['versions'] as $packageName => $package) {
        $versions[$packageName] = $package['version'] ?? null;
        if ($package['dev_requirement'] ?? false) {
            $dev[] = $packageName;
        }
    }
}
ksort($versions);
sort($dev);

// The classes of the services, which the autoloader loads when a test
// makes a service: declared here so that "classes" has them.
$load = static function (mixed $value) use (&$load): void {
    if (is_array($value)) {
        array_walk($value, $load);
    } elseif ($value instanceof Definition) {
        $class = $value->getClass();
        if (is_string($class) && !str_contains($class, '%')) {
            class_exists($class) || interface_exists($class);
        }
        $load($value->getArguments());
        $load($value->getMethodCalls());
        $load($value->getProperties());
        $load($value->getFactory());
    } elseif ($value instanceof ArgumentInterface) {
        $load($value->getValues());
    }
};

$compile = \Closure::bind(static function ($kernel): ContainerBuilder {
    $kernel->initializeBundles();
    $container = $kernel->buildContainer();
    $container->compile();

    return $container;
}, null, PreviewKernel::class);

$fs = new Filesystem();
$fs->remove($app);
$fs->dumpFile($app.'/assets/styles/app.css', "@import \"tailwindcss\";\n");
$fs->mirror($project.'/tests/Fixtures/kits/preview', $app.'/kits/acme');

foreach ([
    [true, true],
    [['kits' => ['shadcn', $project.'/tests/Fixtures/kits/preview']], true],
    [['kits' => ['shadcn', 'kits/acme']], true],
    [false, true],
    [['kits' => ['bootstrap']], false],
] as [$preview, $withTailwind]) {
    $kernel = new PreviewKernel($app, $preview, $withTailwind);
    $load($compile($kernel)->getDefinitions());
    $kernel = new PreviewKernel($app, $preview, $withTailwind);
    $kernel->boot();
    $kernel->getContainer()->get('test.asset_mapper')->getAsset('@symfony/ux-toolkit/preview/ux-toolkit-shadcn.js');
    $kernel->shutdown();
}
$fs->remove($app);

echo json_encode([
    'versions' => $versions,
    'dev' => $dev,
    'classes' => declared_classes($root),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
