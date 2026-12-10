<?php
// symfony/ux-icons' tests/Fixtures/TestKernel.php (FrameworkBundle,
// TwigBundle, TwigComponentBundle, UXIconsBundle), built as upstream's
// integration tests build it: in the test environment with debug, on the
// install `composer install` gives in symfony/ux-icons (oracle/kernel/
// composer.json, installed in upstream/kernel-vendor by scripts/record.sh).
// (scripts/record.sh ux-icons-kernel)
//
// The checkout is mounted read-only and TestKernel is final, so the
// package is copied to /tmp/ux-icons (the kernel's project directory,
// where it writes var/) and loaded from there.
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
// package ROOT/project.
//
// Output: crates/ux-icons/tests/data/kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Dumper\XmlDumper;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\UX\Icons\Tests\Fixtures\TestKernel;

$project = '/tmp/ux-icons';
(new Filesystem())->remove($project);
(new Filesystem())->mirror('/work/upstream/symfony/ux-icons', $project);
spl_autoload_register(static function (string $class) use ($project): void {
    foreach (['Symfony\\UX\\Icons\\Tests\\' => $project.'/tests/', 'Symfony\\UX\\Icons\\' => $project.'/src/'] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});

$root = static fn (string $s): string => str_replace([$project, '/work/upstream/kernel-vendor/vendor'], ['ROOT/project', 'ROOT/vendor'], $s);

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

$kernel = new TestKernel('test', true);
$compile = \Closure::bind(static function (TestKernel $kernel): ContainerBuilder {
    $kernel->initializeBundles();
    $container = $kernel->buildContainer();
    $container->compile();

    return $container;
}, null, TestKernel::class);
$xml = (new XmlDumper($compile($kernel)))->dump();

echo json_encode([
    'versions' => $versions,
    'dev' => $dev,
    'classes' => declared_classes($root),
    'container' => $root($xml),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
