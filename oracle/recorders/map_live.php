<?php
// symfony/ux-map's ComponentWithMapTrait on symfony/ux-live-component's
// LiveComponentHydrator (scripts/record.sh map-live).
//
// The hydrator is built as in live_component_hydrator.php, with the
// secret "S3CRET". "MapComponent" uses the trait; its instantiateMap()
// gives a map with one marker, one polygon and an extra value.
//
// Output: crates/ux-map/tests/data/live.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/kernel-vendor/vendor/autoload.php';
spl_autoload_register(static function (string $class): void {
    foreach ([
        'Symfony\\UX\\LiveComponent\\' => '/work/upstream/symfony/ux-live-component/src/',
        'Symfony\\UX\\Map\\' => '/work/upstream/symfony/ux-map/src/',
    ] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            require $dir.str_replace('\\', '/', substr($class, \strlen($prefix))).'.php';

            return;
        }
    }
});

use Symfony\Component\PropertyAccess\PropertyAccess;
use Symfony\Component\PropertyInfo\Extractor\ReflectionExtractor;
use Symfony\Component\TypeInfo\TypeResolver\TypeResolver;
use Symfony\UX\LiveComponent\LiveComponentHydrator;
use Symfony\UX\LiveComponent\Metadata\LiveComponentMetadata;
use Symfony\UX\LiveComponent\Metadata\LiveComponentMetadataFactory;
use Symfony\UX\Map\InfoWindow;
use Symfony\UX\Map\Live\ComponentWithMapTrait;
use Symfony\UX\Map\Map;
use Symfony\UX\Map\Marker;
use Symfony\UX\Map\Point;
use Symfony\UX\Map\Polygon;
use Symfony\UX\TwigComponent\ComponentAttributes;
use Symfony\UX\TwigComponent\ComponentFactory;
use Symfony\UX\TwigComponent\ComponentMetadata;
use Twig\Environment;
use Twig\Loader\ArrayLoader;
use Twig\Runtime\EscaperRuntime;

final class MapComponent
{
    use ComponentWithMapTrait;

    protected function instantiateMap(): Map
    {
        return (new Map())
            ->center(new Point(48.8566, 2.3522))
            ->zoom(6.5)
            ->addMarker(new Marker(position: new Point(45.75, 4.85), title: 'Lyon', infoWindow: new InfoWindow(content: '<p>é</p>'), id: 'lyon'))
            ->addPolygon(new Polygon(points: [new Point(48.8566, 2.3522), new Point(45.75, 4.85), new Point(43.2965, 5.3698)], id: 'area'))
            ->extra(['foo' => 'bar']);
    }
}

$twig = new Environment(new ArrayLoader());
$factory = new LiveComponentMetadataFactory(
    (new ReflectionClass(ComponentFactory::class))->newInstanceWithoutConstructor(),
    new ReflectionExtractor(),
    TypeResolver::create(),
);
$hydrator = new LiveComponentHydrator([], PropertyAccess::createPropertyAccessor(), $factory, null, 'S3CRET', $twig);
$metadata = new LiveComponentMetadata(
    new ComponentMetadata(['key' => 'map']),
    $factory->createPropMetadatas(new ReflectionClass(MapComponent::class)),
);
$dehydrate = static fn (MapComponent $component): array => $hydrator->dehydrate($component, new ComponentAttributes([], $twig->getRuntime(EscaperRuntime::class)), $metadata)->getProps();
$thrown = static function (callable $call): array {
    try {
        $call();
    } catch (Throwable $e) {
        // Without the place of the call.
        return [$e::class, preg_replace('/( given), called in .*| in \S+ on line \d+/', '$1', $e->getMessage())];
    }
    throw new LogicException('Nothing was thrown.');
};

$out = ['without_map' => $dehydrate(new MapComponent())];

$component = new MapComponent();
$out['same_object'] = $component->getMap() === $component->getMap();
$out['instantiated'] = $dehydrate($component);

$component->getMap()->zoom(3)->addMarker(new Marker(position: new Point(1, 2)));
$out['changed'] = $props = $dehydrate($component);

$hydrated = new MapComponent();
$hydrator->hydrate($hydrated, $props, [], $metadata);
$out['hydrated'] = $hydrated->getMap()->toArray();
$out['hydrated_again'] = $dehydrate($hydrated);

$given = (new Map())->fitBoundsToMarkers();
$component = new MapComponent();
$out['mount_rest'] = $component->initializeMap(['map' => $given, 'other' => 1]);
$out['mount_same_object'] = $component->getMap() === $given;
$component = new MapComponent();
$out['mount_null_rest'] = $component->initializeMap(['map' => null]);
$out['mount_null'] = null === $component->map;
$out['mount_without'] = $component->initializeMap(['other' => 1]);

$out['errors'] = [
    'mount_string' => $thrown(static fn () => (new MapComponent())->initializeMap(['map' => 'text'])),
    'mount_object' => $thrown(static fn () => (new MapComponent())->initializeMap(['map' => new MapComponent()])),
    'initialize_type' => $thrown(static fn () => (new MapComponent())->initializeMap('text')),
    'initialize_count' => $thrown(static fn () => (new MapComponent())->initializeMap()),
    'hydrate_type' => $thrown(static fn () => (new MapComponent())->hydrateMap(1)),
    'dehydrate_type' => $thrown(static fn () => (new MapComponent())->dehydrateMap(null)),
    'dehydrate_empty' => $thrown(static fn () => (new MapComponent())->dehydrateMap(new Map())),
];

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_PRESERVE_ZERO_FRACTION | \JSON_THROW_ON_ERROR)."\n";
