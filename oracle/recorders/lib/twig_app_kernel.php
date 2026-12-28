<?php
// The kernel recorder of a UX package whose tests boot
// tests/Kernel/TwigAppKernel.php (ux-chartjs, ux-react, ux-vue) or more
// kernels of tests/Kernel (ux-dropzone): the recorder sets $name (the
// package, `ux-` left out), $namespace (its PHP namespace), $tmp (the
// directory under sys_get_temp_dir() where the kernel makes its cache
// and log directories) and, for more than one kernel, $kernels (their
// short class names) and, for kernels outside tests/Kernel,
// $kernelNamespace, then includes this file. A package whose directory
// under upstream/symfony is not ux-$name sets $project. A kernel whose
// constructor takes more than ($environment, $debug) is made by
// $newKernel, a closure given the kernel's class. $classKernels makes
// kernels whose containers are compiled only for the classes they
// declare.
// The kernel is built as upstream's tests build it: in the test
// environment with debug, on the install `composer install` gives in the
// package (oracle/<name>-kernel/composer.json, installed in
// upstream/<name>-kernel-vendor by scripts/record.sh).
//
// Records:
// - "versions": vendor/composer/installed.php's versions (package name to
//   normalized version, null for a package only provided or replaced)
//   and "dev": the packages only the root's require-dev reaches;
// - "classes": every class PHP declared once the container was compiled
//   (declared_classes.php);
// - "container": the compiled container, as XmlDumper writes it; with
//   $kernels, "containers": each kernel's, by short class name.
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor, the
// package ROOT/project, the kernel's cache and log directories (a new
// one per kernel) ROOT/cache and ROOT/logs.

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require "/work/upstream/$name-kernel-vendor/vendor/autoload.php";
require __DIR__.'/declared_classes.php';

use Composer\InstalledVersions;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Dumper\XmlDumper;

$project ??= "/work/upstream/symfony/ux-$name";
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
    [
        '~'.preg_quote(sys_get_temp_dir(), '~').'/'.$tmp.'/(cache|logs)_[0-9a-f]+\.[0-9]+~',
        // A kernel whose directories are sys_get_temp_dir().'/'.$tmp.'/'.spl_object_hash($this).'/cache' (and '/log').
        '~'.preg_quote(sys_get_temp_dir(), '~').'/'.$tmp.'/[0-9a-f]{32}/(cache|log)~',
    ],
    'ROOT/$1',
    str_replace([$project, "/work/upstream/$name-kernel-vendor/vendor"], ['ROOT/project', 'ROOT/vendor'], $s),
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

$containers = [];
foreach ($kernels ?? ['TwigAppKernel'] as $kernelName) {
    $kernelClass = ($kernelNamespace ?? $namespace.'\\Tests\\Kernel').'\\'.$kernelName;
    $kernel = isset($newKernel) ? $newKernel($kernelClass) : new $kernelClass('test', true);
    $compile = \Closure::bind(static function ($kernel): ContainerBuilder {
        $kernel->initializeBundles();
        $container = $kernel->buildContainer();
        $container->compile();

        return $container;
    }, null, $kernelClass);
    $containers[$kernelName] = $root((new XmlDumper($compile($kernel)))->dump());
}

// $classKernels: closures that make more kernels (other constructor
// arguments), compiled only for the classes they declare.
foreach ($classKernels ?? [] as $makeKernel) {
    $kernel = $makeKernel();
    \Closure::bind(static function ($kernel): void {
        $kernel->initializeBundles();
        $kernel->buildContainer()->compile();
    }, null, $kernel::class)($kernel);
}

// $translationDirs: the vendor directories whose translation files the
// translator lists: their names, and the contents of the English ones.
$vendorTranslations = [];
foreach ($translationDirs ?? [] as $dir) {
    foreach (glob("/work/upstream/$name-kernel-vendor/vendor/$dir/*") as $file) {
        $vendorTranslations['ROOT/vendor/'.$dir.'/'.basename($file)] = str_contains(basename($file), '.en.') ? file_get_contents($file) : '';
    }
}

echo json_encode([
    'versions' => $versions,
    'dev' => $dev,
    'classes' => declared_classes($root),
    ...($vendorTranslations ? ['vendor_translations' => $vendorTranslations] : []),
    ...(isset($kernels) ? ['containers' => $containers] : ['container' => $containers['TwigAppKernel']]),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
