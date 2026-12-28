<?php
// symfony/ux-live-component's tests/Fixtures/Kernel.php (all its bundles,
// Doctrine and Foundry included; its DoctrineBundle 2.x branches are left
// out: the install has 3.4.2). Built as upstream's functional tests build it: in the test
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
// - "excluded": the fixture components the kernel leaves out (none);
// - "extensions": the loaded PHP extensions (FrameworkExtension asks
//   extension_loaded('session'));
// - "classes": every class PHP declared once the container was compiled
//   and the classes of its services, the fixture entities, DTOs and
//   factories were loaded (lib/declared_classes.php);
// - "container": the compiled container, as XmlDumper writes it;
// - "orm_classes": the fixture entities and DTOs (Entity/, Dto/) in the
//   format of php2rust-doctrine-orm's model recorder (lib/orm_classes.php),
//   for the ORM's class and attribute registries.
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
    require __DIR__.'/lib/orm_classes.php';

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

    // phpunit.dist.xml's <env>.
    $_SERVER['DATABASE_URL'] = $_ENV['DATABASE_URL'] = 'sqlite:///%kernel.project_dir%/var/data.db';
    putenv('DATABASE_URL='.$_SERVER['DATABASE_URL']);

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
    // The CSRF services of the environments of LiveRequestCsrfTest.
    foreach (['stateful_csrf', 'stateless_csrf'] as $environment) {
        $load($compile(new Kernel($environment, true))->getDefinitions());
    }

    // The fixture entities, DTOs and factories, which Doctrine's mapping
    // drivers and Foundry load when a test uses them.
    $orm = [];
    foreach (['Entity', 'Dto', 'Factory'] as $dir) {
        foreach (glob($project.'/tests/Fixtures/'.$dir.'/*.php') as $file) {
            $class = 'Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\'.$dir.'\\'.basename($file, '.php');
            class_exists($class) || interface_exists($class) || enum_exists($class);
            if ('Factory' !== $dir) {
                $orm[] = $class;
            }
        }
    }

    echo json_encode([
        'versions' => $versions,
        'dev' => $dev,
        'excluded' => Kernel::EXCLUDED,
        'extensions' => get_loaded_extensions(),
        'classes' => declared_classes($root),
        'container' => $root($xml),
        // The file of each class: the ORM's attribute driver finds the
        // entities of a directory by the files of the declared classes.
        'orm_classes' => array_map(
            static fn (array $class): array => $class + ['file' => $root((new ReflectionClass($class['name']))->getFileName())],
            describe_ordered($orm),
        ),
    ], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
}
