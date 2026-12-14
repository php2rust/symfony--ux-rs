<?php
// symfony/ux-chartjs' tests/Kernel/TwigAppKernel.php (FrameworkBundle,
// TwigBundle, StimulusBundle, ChartjsBundle), built as upstream's tests
// build it: in the test environment with debug, on the install
// `composer install` gives in symfony/ux-chartjs (oracle/chartjs-kernel/
// composer.json, installed in upstream/chartjs-kernel-vendor by
// scripts/record.sh). (scripts/record.sh chartjs-kernel)
//
// Records:
// - "versions": vendor/composer/installed.php's versions (package name to
//   normalized version, null for a package only provided or replaced)
//   and "dev": the packages only the root's require-dev reaches;
// - "classes": every class PHP declared once the container was compiled
//   (lib/declared_classes.php);
// - "container": the compiled container, as XmlDumper writes it.
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor, the
// package ROOT/project, the kernel's cache and log directories (under
// sys_get_temp_dir()/chartjs_bundle, a new one per kernel) ROOT/cache
// and ROOT/logs.
//
// Output: crates/ux-chartjs/tests/data/kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/chartjs-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Dumper\XmlDumper;
use Symfony\UX\Chartjs\Tests\Kernel\TwigAppKernel;

$project = '/work/upstream/symfony/ux-chartjs';
spl_autoload_register(static function (string $class) use ($project): void {
    foreach (['Symfony\\UX\\Chartjs\\Tests\\' => $project.'/tests/', 'Symfony\\UX\\Chartjs\\' => $project.'/src/'] as $prefix => $dir) {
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
    '~'.preg_quote(sys_get_temp_dir(), '~').'/chartjs_bundle/(cache|logs)_[0-9a-f]+\.[0-9]+~',
    'ROOT/$1',
    str_replace([$project, '/work/upstream/chartjs-kernel-vendor/vendor'], ['ROOT/project', 'ROOT/vendor'], $s),
);

$versions = [];
$dev = [];
foreach (InstalledVersions::getAllRawData() as $data) {
    foreach ($data['versions'] as $name => $package) {
        $versions[$name] = $package['version'] ?? null;
        if ($package['dev_requirement'] ?? false) {
            $dev[] = $name;
        }
    }
}
ksort($versions);
sort($dev);

$kernel = new TwigAppKernel('test', true);
$compile = \Closure::bind(static function (TwigAppKernel $kernel): ContainerBuilder {
    $kernel->initializeBundles();
    $container = $kernel->buildContainer();
    $container->compile();

    return $container;
}, null, TwigAppKernel::class);
$xml = (new XmlDumper($compile($kernel)))->dump();

echo json_encode([
    'versions' => $versions,
    'dev' => $dev,
    'classes' => declared_classes($root),
    'container' => $root($xml),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
