<?php
// Describes the entities of symfony/ux-turbo's tests/Fixtures/Entity
// (Membership, Player, Team) in the format of php2rust-doctrine-orm's
// model recorder (lib/orm_classes.php), each with its file, and their
// #[Broadcast] attributes (key "broadcast": class => list of the options
// of each attribute), which the ORM's format leaves out.
// symfony_doctrine_bridge's test::recorded_classes::declare() declares the
// classes on the Rust side.
//
// Run with scripts/record.sh turbo-orm-classes (the Doctrine install of
// oracle/pagination-orm).
// Output: crates/ux-turbo/tests/data/orm_classes.json

namespace {
    ini_set('display_errors', 'stderr');
    error_reporting(E_ALL);
    require '/work/upstream/pagination-orm-vendor/vendor/autoload.php';
    require __DIR__.'/lib/typed.php';
    require __DIR__.'/lib/orm_classes.php';

    $root = '/work/upstream/symfony/ux-turbo/';
    $prefixes = [
        'Symfony\\UX\\Turbo\\Tests\\' => $root.'tests/',
        'Symfony\\UX\\Turbo\\' => $root.'src/',
    ];
    spl_autoload_register(static function (string $class) use ($prefixes): void {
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

    $prefix = 'Symfony\\UX\\Turbo\\Tests\\Fixtures\\Entity\\';
    $names = [];
    foreach (glob($root.'tests/Fixtures/Entity/*.php') as $file) {
        $names[] = $prefix.basename($file, '.php');
    }
    sort($names);

    $broadcast = [];
    foreach ($names as $name) {
        foreach ((new ReflectionClass($name))->getAttributes(Symfony\UX\Turbo\Attribute\Broadcast::class) as $attribute) {
            $broadcast[$name][] = $attribute->newInstance()->options;
        }
    }

    echo json_encode([
        'php' => PHP_VERSION,
        'classes' => array_map(
            static fn (array $class): array => $class + ['file' => substr((new ReflectionClass($class['name']))->getFileName(), strlen($root))],
            describe_ordered($names),
        ),
        'broadcast' => $broadcast,
    ], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
}
