<?php
// symfony/ux-pagination's UXPaginationTestKernel (in
// tests/Integration/UXPaginationIntegrationTest.php), in each environment
// the test boots: test, controller_injection, bootstrap_theme and
// no_translator. Built as upstream's test builds it: with debug, on the
// install `composer install` gives in the package
// (oracle/pagination-kernel/composer.json, installed in
// upstream/pagination-kernel-vendor by scripts/record.sh), with
// ux-pagination loaded from upstream/symfony.
// (scripts/record.sh pagination-kernel)
//
// The checkout is mounted read-only, so the package is copied to
// /tmp/ux-pagination (the kernel's project directory, found from its
// file) and loaded from there. The test file also declares the test case,
// whose parent (KernelTestCase) needs PHPUnit, which the install leaves
// out: in the copy, the file keeps its other classes (the kernel, the
// controller and NamedPaginatorConsumer) and loses the test case.
//
// Records:
// - "versions" and "dev" as lib/twig_app_kernel.php records them;
// - "classes": every class PHP declared once the containers were
//   compiled and the classes of their services were loaded
//   (lib/declared_classes.php);
// - "containers": each environment's compiled container, as XmlDumper
//   writes it.
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor, the
// package ROOT/project, the kernel's cache and log directories ROOT/cache
// and ROOT/logs.
//
// Output: crates/ux-pagination/tests/data/kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/pagination-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Symfony\Component\DependencyInjection\Argument\ArgumentInterface;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Definition;
use Symfony\Component\DependencyInjection\Dumper\XmlDumper;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\UX\Pagination\Tests\Integration\UXPaginationTestKernel;

$project = '/tmp/ux-pagination';
(new Filesystem())->remove($project);
(new Filesystem())->mirror('/work/upstream/symfony/ux-pagination', $project);

// The test file without its test case: its namespace and imports, then
// the classes after the test case.
$test = $project.'/tests/Integration/UXPaginationIntegrationTest.php';
$source = file_get_contents($test);
$head = substr($source, 0, strpos($source, '/**'."\n".' * Boots a real kernel'));
$tail = substr($source, strpos($source, 'final class UXPaginationTestKernel'));
file_put_contents($test, $head.$tail);

$namespace = 'Symfony\\UX\\Pagination';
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

require $test;

$root = static fn (string $s): string => preg_replace(
    '~'.preg_quote(sys_get_temp_dir(), '~').'/ux_pagination_tests/(cache|log)(/[0-9]+)?(/[a-z_]+)?~',
    'ROOT/$1$3',
    str_replace([$project, '/work/upstream/pagination-kernel-vendor/vendor'], ['ROOT/project', 'ROOT/vendor'], $s),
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
foreach (['test', 'controller_injection', 'bootstrap_theme', 'no_translator'] as $environment) {
    $kernel = new UXPaginationTestKernel($environment, true);
    $compile = \Closure::bind(static function ($kernel): ContainerBuilder {
        $kernel->initializeBundles();
        $container = $kernel->buildContainer();
        $container->compile();

        return $container;
    }, null, UXPaginationTestKernel::class);
    $container = $compile($kernel);
    $load($container->getDefinitions());
    $containers[$environment] = $root((new XmlDumper($container))->dump());
}

echo json_encode([
    'versions' => $versions,
    'dev' => $dev,
    'classes' => declared_classes($root),
    'containers' => $containers,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
