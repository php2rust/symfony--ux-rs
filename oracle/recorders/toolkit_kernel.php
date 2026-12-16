<?php
// symfony/ux-toolkit's tests/Fixtures/Kernel.php, the KERNEL_CLASS of its
// phpunit.dist.xml, in the test environment with debug, as
// KernelTestCase boots it, on the install `composer install` gives in the
// package (oracle/toolkit-kernel/composer.json, installed in
// upstream/toolkit-kernel-vendor by scripts/record.sh), with ux-toolkit
// loaded from upstream/symfony.
// (scripts/record.sh toolkit-kernel)
//
// The checkout is mounted read-only, so the package is copied to
// /tmp/ux-toolkit (the kernel's project directory, found from its
// composer.json) and loaded from there.
//
// Records:
// - "versions" and "dev" as lib/twig_app_kernel.php records them;
// - "classes": every class PHP declared once the container was compiled
//   and the classes of its services were loaded
//   (lib/declared_classes.php);
// - "container": the compiled container, as XmlDumper writes it.
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor, the
// package ROOT/project.
//
// Output: crates/ux-toolkit/tests/data/kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/toolkit-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Symfony\Component\DependencyInjection\Argument\ArgumentInterface;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Definition;
use Symfony\Component\DependencyInjection\Dumper\XmlDumper;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\UX\Toolkit\Tests\Fixtures\Kernel;

$project = '/tmp/ux-toolkit';
(new Filesystem())->remove($project);
(new Filesystem())->mirror('/work/upstream/symfony/ux-toolkit', $project);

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

$root = static fn (string $s): string => str_replace([$project, '/work/upstream/toolkit-kernel-vendor/vendor'], ['ROOT/project', 'ROOT/vendor'], $s);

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

$kernel = new Kernel('test', true);
$compile = \Closure::bind(static function ($kernel): ContainerBuilder {
    $kernel->initializeBundles();
    $container = $kernel->buildContainer();
    $container->compile();

    return $container;
}, null, Kernel::class);
$container = $compile($kernel);
$load($container->getDefinitions());

echo json_encode([
    'versions' => $versions,
    'dev' => $dev,
    'classes' => declared_classes($root),
    'container' => $root((new XmlDumper($container))->dump()),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
