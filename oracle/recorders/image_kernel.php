<?php
// symfony/ux-image's tests/Fixtures/TestKernel.php, in each environment
// its tests boot: test, no_auto_format, bare, no_twig, env_placeholder,
// default_placeholder, preset_env_fit and preset_typo (whose compilation
// fails: its exception is recorded). Built as upstream's tests build it:
// with debug, on the install `composer install` gives in the package
// (oracle/image-kernel/composer.json, installed in
// upstream/image-kernel-vendor by scripts/record.sh), with ux-image
// loaded from upstream/symfony.
// (scripts/record.sh image-kernel)
//
// The checkout is mounted read-only, so the package is copied to
// /tmp/ux-image (the kernel's project directory, found from its file)
// and loaded from there.
//
// Records:
// - "versions" and "dev" as lib/twig_app_kernel.php records them;
// - "classes": every class PHP declared once the containers were
//   compiled and the classes of their services were loaded
//   (lib/declared_classes.php);
// - "containers": each environment's compiled container, as XmlDumper
//   writes it;
// - "errors": the class and message of a compilation that throws.
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor, the
// package ROOT/project, the kernel's cache and log directories ROOT/cache
// and ROOT/logs.
//
// Output: crates/ux-image/tests/data/kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/image-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Symfony\Component\DependencyInjection\Argument\ArgumentInterface;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Definition;
use Symfony\Component\DependencyInjection\Dumper\XmlDumper;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\UX\Image\Tests\Fixtures\TestKernel;

$project = '/tmp/ux-image';
(new Filesystem())->remove($project);
(new Filesystem())->mirror('/work/upstream/symfony/ux-image', $project);

$namespace = 'Symfony\\UX\\Image';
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

$root = static fn (string $s): string => preg_replace(
    '~'.preg_quote(sys_get_temp_dir(), '~').'/ux_image_bundle/(cache|log)(/[0-9]+)?(/[a-z_]+)?~',
    'ROOT/$1$3',
    str_replace([$project, '/work/upstream/image-kernel-vendor/vendor'], ['ROOT/project', 'ROOT/vendor'], $s),
);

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

$containers = [];
$errors = [];
foreach (['test', 'no_auto_format', 'bare', 'no_twig', 'env_placeholder', 'default_placeholder', 'preset_env_fit', 'preset_typo'] as $environment) {
    $kernel = new TestKernel($environment, true);
    $compile = \Closure::bind(static function ($kernel): ContainerBuilder {
        $kernel->initializeBundles();
        $container = $kernel->buildContainer();
        $container->compile();

        return $container;
    }, null, TestKernel::class);
    try {
        $container = $compile($kernel);
    } catch (\Throwable $e) {
        $errors[$environment] = ['class' => $e::class, 'message' => $root($e->getMessage())];
        continue;
    }
    $load($container->getDefinitions());
    $containers[$environment] = $root((new XmlDumper($container))->dump());
}

echo json_encode([
    'versions' => $versions,
    'dev' => $dev,
    'classes' => declared_classes($root),
    'containers' => $containers,
    'errors' => $errors,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
