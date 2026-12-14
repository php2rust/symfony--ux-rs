<?php
// symfony/ux-chartjs' tests/Kernel/TwigAppKernel.php (FrameworkBundle,
// TwigBundle, StimulusBundle, ChartjsBundle), built as upstream's tests
// build it: in the test environment with debug, on the install `composer
// install` gives in symfony/ux-chartjs (oracle/chartjs-kernel/
// composer.json, installed in upstream/chartjs-kernel-vendor by
// scripts/record.sh). (scripts/record.sh chartjs-kernel)
//
// The checkout is mounted read-only, so the package is copied to
// /tmp/ux-chartjs (the kernel's project directory: Kernel finds its
// composer.json) and loaded from there. The kernel's cache and log
// directories are new ones under sys_get_temp_dir()/chartjs_bundle; they
// are written as ROOT/chartjs_bundle/cache and ROOT/chartjs_bundle/logs.
//
// Records "versions", "dev", "classes" and "container" as
// ux_icons_kernel.php does.
//
// Output: crates/ux-chartjs/tests/data/kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/chartjs-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Dumper\XmlDumper;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\UX\Chartjs\Tests\Kernel\TwigAppKernel;

$project = '/tmp/ux-chartjs';
(new Filesystem())->remove($project);
(new Filesystem())->mirror('/work/upstream/symfony/ux-chartjs', $project);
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

$tmp = sys_get_temp_dir().'/chartjs_bundle/';
$root = static fn (string $s): string => preg_replace(
    '~'.preg_quote($tmp, '~').'(cache|logs)_[0-9a-f.]+~',
    'ROOT/chartjs_bundle/$1',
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
