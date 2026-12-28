<?php
// symfony/ux-native's tests/AppKernel.php (FrameworkBundle and
// UXNativeBundle, tests/config.php), built as upstream's tests build it:
// new AppKernel('test') (debug false; tests/config.php sets kernel.debug),
// on the install `composer install` gives in the package
// (oracle/native-kernel/composer.json, installed in
// upstream/native-kernel-vendor by scripts/record.sh), with ux-native
// loaded from upstream/symfony. (scripts/record.sh native-kernel)
//
// The checkout is mounted read-only, so the package is copied to
// /tmp/ux-native (the kernel's project directory, where it writes var/)
// and loaded from there.
//
// Records:
// - "versions" and "dev" as lib/twig_app_kernel.php records them;
// - "classes": every class PHP declared once the container was compiled
//   and the test configuration factories were loaded
//   (lib/declared_classes.php);
// - "container": the compiled container, as XmlDumper writes it;
// - "messages": what ConfigurationBuilder::get() throws for a path
//   without a configuration (FileNotFoundException builds its own
//   message around the one it is given).
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor, the
// package ROOT/project.
//
// Output: crates/ux-native/tests/data/kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/native-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Dumper\XmlDumper;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\UX\Native\ConfigurationBuilder;
use Symfony\Component\HttpKernel\Kernel;
use Symfony\UX\Native\Tests\AppKernel;
use Symfony\UX\Native\Tests\Fixtures\Navigation\NavigationKernel;

$project = '/tmp/ux-native';
(new Filesystem())->remove($project);
(new Filesystem())->mirror('/work/upstream/symfony/ux-native', $project);
spl_autoload_register(static function (string $class) use ($project): void {
    $prefixes = [
        'Symfony\\UX\\Native\\Tests\\' => $project.'/tests/',
        'Symfony\\UX\\Native\\' => $project.'/src/',
    ];
    foreach ($prefixes as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});

$root = static fn (string $s): string => str_replace(
    [$project, '/work/upstream/native-kernel-vendor/vendor'],
    ['ROOT/project', 'ROOT/vendor'],
    $s,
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

$compile = \Closure::bind(static function (Kernel $kernel): ContainerBuilder {
    $kernel->initializeBundles();
    $container = $kernel->buildContainer();
    $container->compile();

    return $container;
}, null, Kernel::class);
$container = $compile(new AppKernel('test'));

// The kernel of tests/Functional/NavigationTest.php, as WebTestCase makes it.
$navigation = $compile(new NavigationKernel('test', true));

// The configuration factories of tests/config.php.
class_exists(Symfony\UX\Native\Tests\IosConfigurationFactory::class);
class_exists(Symfony\UX\Native\Tests\AndroidConfigurationFactory::class);
class_exists(Symfony\UX\Native\Configuration\Rule::class);

$messages = [];
try {
    (new ConfigurationBuilder('/tmp'))->get('/config/unknown.json');
} catch (\Throwable $e) {
    $messages['get_unknown'] = ['class' => $e::class, 'message' => $e->getMessage()];
}

echo json_encode([
    'versions' => $versions,
    'dev' => $dev,
    'classes' => declared_classes($root),
    'container' => $root((new XmlDumper($container))->dump()),
    'extensions' => get_loaded_extensions(),
    'navigation_container' => $root((new XmlDumper($navigation))->dump()),
    'messages' => $messages,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
