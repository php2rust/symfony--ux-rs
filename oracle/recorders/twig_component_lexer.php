<?php
// symfony/ux-twig-component ComponentLexer vectors
// (crates/ux-twig-component/tests/data/component_lexer.json): for each
// template, what Environment::tokenize() gives with
// setLexer(new ComponentLexer($twig)), as the TokenStream's string (one
// token a line), or the exception as "Class: message". The templates are
// the ones tests/Integration/ComponentLexerTest.php renders and edge
// cases (line numbers after the rewrite, \r\n, errors).
// Output: crates/ux-twig-component/tests/data/component_lexer.json
// (scripts/record.sh twig-component-lexer).

$work = getenv('ORACLE_WORK') ?: '/work';
require $work.'/upstream/symfony/deprecation-contracts/function.php';
spl_autoload_register(function (string $class) use ($work): void {
    $roots = [
        'Symfony\\UX\\TwigComponent\\' => $work.'/upstream/symfony/ux-twig-component/src/',
        'Twig\\' => $work.'/upstream/twig/twig/src/',
    ];
    foreach ($roots as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});

use Symfony\UX\TwigComponent\Twig\ComponentLexer;
use Twig\Environment;
use Twig\Loader\ArrayLoader;
use Twig\Source;

$fixtures = $work.'/upstream/symfony/ux-twig-component/tests/Fixtures/templates/tags';
$templates = [];
foreach (['open_tag', 'self_close_tag', 'embedded_component'] as $name) {
    $templates['tags/'.$name.'.html.twig'] = file_get_contents($fixtures.'/'.$name.'.html.twig');
}
$templates += [
    'no_component' => "a {{ b }} <twig c",
    'line_after_rewrite' => "<twig:Alert\n  type=\"x\"\n/>\n{{ 1 + }}",
    'crlf' => "<twig:Alert>\r\n{{ x }}\r\n</twig:Alert>",
    'unclosed' => "\n<twig:Alert>",
    'mismatched' => "<twig:Alert>\n</twig:Other>",
    'block' => "<twig:Card><twig:block name=\"footer\">F</twig:block>body</twig:Card>",
    'verbatim' => "{% verbatim %}<twig:Alert />{% endverbatim %}<twig:Alert />",
];

$twig = new Environment(new ArrayLoader());
$twig->setLexer(new ComponentLexer($twig));
$out = [];
foreach ($templates as $name => $code) {
    try {
        $out[$name] = ['code' => $code, 'tokens' => (string) $twig->tokenize(new Source($code, $name))];
    } catch (\Throwable $e) {
        $out[$name] = ['code' => $code, 'error' => sprintf('%s: %s', $e::class, $e->getMessage())];
    }
}
echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
