<?php
// symfony/ux-live-component's tests/Fixtures/Kernel.php, reduced to the
// bundles the Rust port has: FrameworkBundle, TwigBundle, SecurityBundle,
// TwigComponentBundle, LiveComponentBundle and StimulusBundle (Doctrine
// and Foundry are not ported, so their configuration, the serializer
// normalizers and the fixture components that need them are left out). Built as upstream's functional tests build it: in the test
// environment with debug, on the install upstream's composer.json gives (oracle/live-kernel/composer.json,
// installed in upstream/live-kernel-vendor by scripts/record.sh), with
// ux-live-component loaded from upstream/symfony.
// (scripts/record.sh live-component-kernel)
//
// The checkout is mounted read-only, so the package is copied to
// /tmp/ux-live-component (the kernel's project directory, where it
// writes var/) and loaded from there.
//
// Records:
// - "versions" and "dev" as ux_icons_kernel.php records them;
// - "excluded": the fixture components the reduced kernel leaves out;
// - "extensions": the loaded PHP extensions (FrameworkExtension asks
//   extension_loaded('session'));
// - "classes": every class PHP declared once the container was compiled
//   and the classes of its services were loaded (lib/declared_classes.php);
// - "container": the compiled container, as XmlDumper writes it.
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor, the
// package ROOT/project.
//
// The reduced Kernel class is in lib/live_component_kernel.php.
//
// Output: crates/ux-live-component/tests/data/kernel.json

namespace {
    ini_set('display_errors', 'stderr');
    error_reporting(E_ALL);
    require '/work/upstream/live-kernel-vendor/vendor/autoload.php';
    require __DIR__.'/lib/declared_classes.php';

    use Composer\InstalledVersions;
    use Symfony\Component\DependencyInjection\Argument\ArgumentInterface;
    use Symfony\Component\DependencyInjection\ContainerBuilder;
    use Symfony\Component\DependencyInjection\Definition;
    use Symfony\Component\DependencyInjection\Dumper\XmlDumper;
    use Symfony\Component\Filesystem\Filesystem;
    use Symfony\UX\LiveComponent\Tests\Fixtures\Kernel;

    $project = '/tmp/ux-live-component';
    (new Filesystem())->remove($project);
    (new Filesystem())->mirror('/work/upstream/symfony/ux-live-component', $project);
    spl_autoload_register(static function (string $class) use ($project): void {
        $prefixes = [
            'Symfony\\UX\\LiveComponent\\Tests\\' => $project.'/tests/',
            'Symfony\\UX\\LiveComponent\\' => $project.'/src/',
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

    require __DIR__.'/lib/live_component_kernel.php';

    $root = static fn (string $s): string => str_replace(
        [$project, '/work/upstream/live-kernel-vendor/vendor'],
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

    $kernel = new Kernel('test', true);
    $compile = \Closure::bind(static function (Kernel $kernel): ContainerBuilder {
        $kernel->initializeBundles();
        $container = $kernel->buildContainer();
        $container->compile();

        return $container;
    }, null, Kernel::class);
    $container = $compile($kernel);
    $xml = (new XmlDumper($container))->dump();

    // The classes of the services, which the autoloader loads when a
    // request makes a service (the security voters and strategies, for
    // example): declared here so that "classes" has them.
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
    $load($container->getDefinitions());

    echo json_encode([
        'versions' => $versions,
        'dev' => $dev,
        'excluded' => Kernel::EXCLUDED,
        'extensions' => get_loaded_extensions(),
        'classes' => declared_classes($root),
        'container' => $root($xml),
    ], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
}
