<?php
// The services of symfony/ux-twig-component that an application uses by
// their interfaces
// (crates/ux-twig-component/tests/data/objects.json): the template finder,
// a finder of an application's own class that decorates it, and
// createAndRender() of a renderer whose factory has the own finder. For
// each call: what it gives, or the exception. The templates are those of
// crates/ux-twig-component/tests/fixtures/templates.
// Output: crates/ux-twig-component/tests/data/objects.json
// (scripts/record.sh twig-component-objects).

$work = getenv('ORACLE_WORK') ?: '/work';
require $work.'/upstream/kernel-vendor/vendor/autoload.php';

use Symfony\Component\DependencyInjection\ServiceLocator;
use Symfony\Component\EventDispatcher\EventDispatcher;
use Symfony\Component\PropertyAccess\PropertyAccess;
use Symfony\UX\TwigComponent\ComponentFactory;
use Symfony\UX\TwigComponent\ComponentProperties;
use Symfony\UX\TwigComponent\ComponentRenderer;
use Symfony\UX\TwigComponent\ComponentRendererInterface;
use Symfony\UX\TwigComponent\ComponentStack;
use Symfony\UX\TwigComponent\ComponentTemplateFinder;
use Symfony\UX\TwigComponent\ComponentTemplateFinderInterface;
use Symfony\UX\TwigComponent\Twig\ComponentExtension;
use Twig\Environment;
use Twig\Loader\FilesystemLoader;

final class ShopFinder implements ComponentTemplateFinderInterface
{
    public function __construct(private ComponentTemplateFinderInterface $decorated)
    {
    }

    public function findAnonymousComponentTemplate(string $name): ?string
    {
        if ('shop:closed' === $name) {
            throw new DomainException('The shop is closed.', 7);
        }

        return $this->decorated->findAnonymousComponentTemplate(str_replace('shop:', '', $name));
    }
}

$loader = new FilesystemLoader($work.'/crates/ux-twig-component/tests/fixtures/templates');
$twig = new Environment($loader, ['strict_variables' => true]);
$twig->addExtension(new ComponentExtension());
$finder = new ComponentTemplateFinder($loader, 'components');
$shop = new ShopFinder($finder);
$accessor = PropertyAccess::createPropertyAccessor();
$dispatcher = new EventDispatcher();
$factory = new ComponentFactory($shop, new ServiceLocator([]), $accessor, $dispatcher, [], [], $twig);
$renderer = new ComponentRenderer($twig, $dispatcher, $factory, new ComponentProperties($accessor), new ComponentStack());

$calls = [
    'finder_interface' => static fn () => $finder instanceof ComponentTemplateFinderInterface,
    'renderer_interface' => static fn () => $renderer instanceof ComponentRendererInterface,
    'found' => static fn () => $finder->findAnonymousComponentTemplate('CommaProps'),
    'not_found' => static fn () => $finder->findAnonymousComponentTemplate('shop:CommaProps'),
    'rendered' => static fn () => $renderer->createAndRender('shop:CommaProps', ['bar' => '<b>']),
    'no_props' => static fn () => $renderer->createAndRender('shop:BasicComponent'),
    'unknown' => static fn () => $renderer->createAndRender('shop:Missing', []),
    'closed' => static fn () => $renderer->createAndRender('shop:closed', []),
];
$results = [];
foreach ($calls as $name => $call) {
    try {
        $results[$name] = ['gives' => $call()];
    } catch (Throwable $e) {
        $results[$name] = ['class' => $e::class, 'message' => $e->getMessage(), 'code' => $e->getCode()];
    }
}
echo json_encode($results, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
