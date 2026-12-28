<?php
// The cases of symfony/ux-toolkit's ComponentsRenderingTest
// (provideTestComponentRendering(): every example of every component
// recipe of every kit shipped with the Toolkit), the strings the tests
// give `createTemplate()` (those cases' code, KitContextRunnerTest's and
// the other rendering tests' of tests/Functional), on the install of
// oracle/toolkit-kernel/composer.json, with ux-toolkit loaded from
// upstream/symfony.
// (scripts/record.sh toolkit-examples)
//
// Records "cases": [name, kit, recipe, code], name as PHPUnit names the
// data set ("Kit %s, component %s, example #%d").
//
// Output: crates/ux-toolkit/tests/data/component_examples.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/toolkit-kernel-vendor/vendor/autoload.php';

use Symfony\Component\Filesystem\Filesystem;
use Symfony\UX\Toolkit\Kit\KitSynchronizer;
use Symfony\UX\Toolkit\Recipe\RecipeSynchronizer;
use Symfony\UX\Toolkit\Recipe\RecipeType;
use Symfony\UX\Toolkit\Registry\LocalRegistry;
use Symfony\UX\Toolkit\Tests\TestHelperTrait;

$project = '/work/upstream/symfony/ux-toolkit';
$namespace = 'Symfony\\UX\\Toolkit';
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

// TestHelperTrait::createLocalKit() as a static helper.
$helper = new class {
    use TestHelperTrait;

    public static function kit(string $name)
    {
        return self::createLocalKit($name);
    }
};

$filesystem = new Filesystem();
$kitSynchronizer = new KitSynchronizer($filesystem, new RecipeSynchronizer());

$cases = [];
foreach (LocalRegistry::getAvailableKitsName() as $kitName) {
    $kit = $helper::kit($kitName);
    $kitSynchronizer->synchronize($kit);

    foreach ($kit->getRecipes(RecipeType::Component) as $recipe) {
        foreach ($recipe->getExamples() as $i => $example) {
            $cases[] = [sprintf('Kit %s, component %s, example #%d', $kitName, $recipe->name, $i), $kitName, $recipe->name, $example['code']];
        }
    }
}

echo json_encode([
    'cases' => $cases,
    'strings' => [
        '<twig:AspectRatio ratio="{{ 16 / 9 }}">Hello world</twig:AspectRatio>',
        '<twig:Calendar month="2026-09-01" today="2026-09-01" />',
        '<twig:Calendar month="2026-09-01" today="2026-09-01" locale="en" />',
        ...array_merge(...array_map(static fn (string $recipe): array => [
            sprintf('<twig:%1$s id="demo"><twig:%1$s:Content>Content</twig:%1$s:Content></twig:%1$s>', $recipe),
            sprintf('<twig:%1$s id="demo"><twig:%1$s:Content closedby="closerequest">Content</twig:%1$s:Content></twig:%1$s>', $recipe),
        ], ['Dialog', 'Sheet', 'Drawer'])),
        '<twig:MessageScroller:Button direction="start" />',
        '<twig:MessageScroller:Button><span class="label">Latest</span></twig:MessageScroller:Button>',
        '<twig:Progress value="25" />',
        '<twig:Tooltip id="demo"><twig:Tooltip:Content>Content</twig:Tooltip:Content></twig:Tooltip>',
    ],
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
