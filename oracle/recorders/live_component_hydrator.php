<?php
// symfony/ux-live-component's LiveComponentHydrator: dehydrated props and
// their checksums (scripts/record.sh live-component-hydrator).
//
// The hydrator is built as the container builds
// ux.live_component.component_hydrator, with the test kernel's secret
// "S3CRET"; the metadata factory reads the live props with a
// ReflectionExtractor. Cases:
// - "scalar_types": tests/Fixtures/Component/ScalarTypes with the dummy
//   live id attribute mountComponent() adds;
// - "nested": a component whose array prop has keys out of order, nested
//   arrays and characters json_encode() escapes, a field name and a
//   nullable prop;
// - "from_parent": addChecksumToData(['shouldUppercase' => true],
//   '__testing', 'propsFromParent').
//
// Output: crates/ux-live-component/tests/data/live_component_hydrator.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/kernel-vendor/vendor/autoload.php';
spl_autoload_register(static function (string $class): void {
    foreach ([
        'Symfony\\UX\\LiveComponent\\Tests\\' => '/work/upstream/symfony/ux-live-component/tests/',
        'Symfony\\UX\\LiveComponent\\' => '/work/upstream/symfony/ux-live-component/src/',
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
use Symfony\UX\LiveComponent\Attribute\LiveProp;
use Symfony\UX\LiveComponent\LiveComponentHydrator;
use Symfony\UX\LiveComponent\Metadata\LiveComponentMetadata;
use Symfony\UX\LiveComponent\Metadata\LiveComponentMetadataFactory;
use Symfony\UX\LiveComponent\Tests\Fixtures\Component\ScalarTypes;
use Symfony\UX\TwigComponent\ComponentAttributes;
use Symfony\UX\TwigComponent\ComponentFactory;
use Symfony\UX\TwigComponent\ComponentMetadata;
use Twig\Environment;
use Twig\Loader\ArrayLoader;
use Twig\Runtime\EscaperRuntime;

final class NestedProps
{
    #[LiveProp(writable: true)]
    public array $data = [
        'z' => 1,
        'a' => ['y' => "é/<>&'\"\u{2028}", 'b' => 2.5, 'c' => null],
        'list' => [3, 1, 2],
        10 => true,
        2 => 'two',
    ];

    #[LiveProp(fieldName: 'renamed')]
    public string $name = 'Ryan';

    #[LiveProp]
    public ?int $count = null;

    public string $notLive = 'x';
}

$twig = new Environment(new ArrayLoader());
$factory = new LiveComponentMetadataFactory(
    (new ReflectionClass(ComponentFactory::class))->newInstanceWithoutConstructor(),
    new ReflectionExtractor(),
    TypeResolver::create(),
);
$hydrator = new LiveComponentHydrator([], PropertyAccess::createPropertyAccessor(), $factory, null, 'S3CRET', $twig);

$dehydrate = static function (object $component, string $key, array $attributes) use ($factory, $hydrator, $twig): array {
    $metadata = new LiveComponentMetadata(
        new ComponentMetadata(['key' => $key]),
        $factory->createPropMetadatas(new ReflectionClass($component)),
    );

    return $hydrator->dehydrate($component, new ComponentAttributes($attributes, $twig->getRuntime(EscaperRuntime::class)), $metadata)->getProps();
};

echo json_encode([
    'scalar_types' => $dehydrate(new ScalarTypes(), 'scalar_types', ['id' => 'in-a-real-scenario-it-would-already-have-one']),
    'nested' => $dehydrate(new NestedProps(), 'nested', []),
    'from_parent' => $hydrator->addChecksumToData(['shouldUppercase' => true], '__testing', LiveComponentHydrator::CHECKSUM_SLOT_PROPS_FROM_PARENT),
], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_PRESERVE_ZERO_FRACTION)."\n";
