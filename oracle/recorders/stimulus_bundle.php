<?php
// symfony/stimulus-bundle vectors
// (crates/stimulus-bundle/tests/data/stimulus_bundle.json):
//
// - "normalize_key", "normalize_controller", "normalize_event": inputs of
//   StimulusAttributes' private normalizeKeyName(),
//   normalizeControllerName() and normalizeEventName(), with what they
//   returned;
// - "formatted": values passed to the private getFormattedValue(), with
//   what it returned;
// - "scenarios": calls of StimulusAttributes' public methods on one
//   object (new StimulusAttributes(new Environment(new ArrayLoader()))),
//   then what (string), toArray() and toEscapedArray() gave, or the
//   exception;
// - "templates": templates that use the Twig functions and filters, each
//   rendered in its own environment (strict_variables, autoescape html)
//   with the extension, with the output or the exception.
//
// Values are typed trees: ["n"], ["b", bool], ["i", int], ["f", repr],
// ["s", base64], ["a", [[key, value], ...]] with int keys or ["s", base64]
// keys. Strings are base64. Errors are "Class: message", without the
// ", called in <file> on line <n>" of PHP's TypeError messages.
// Output: crates/stimulus-bundle/tests/data/stimulus_bundle.json
// (scripts/record.sh stimulus-bundle).

namespace {
$work = getenv('ORACLE_WORK') ?: '/work';
require $work.'/upstream/symfony/deprecation-contracts/function.php';
spl_autoload_register(function (string $class) use ($work): void {
    $roots = [
        'Symfony\\UX\\StimulusBundle\\' => $work.'/upstream/symfony/stimulus-bundle/src/',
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
require_once $work.'/upstream/twig/twig/src/Resources/core.php';
require_once $work.'/upstream/twig/twig/src/Resources/escaper.php';

use Symfony\UX\StimulusBundle\Dto\StimulusAttributes;
use Symfony\UX\StimulusBundle\Helper\StimulusHelper;
use Symfony\UX\StimulusBundle\Twig\StimulusTwigExtension;
use Twig\Environment;
use Twig\Loader\ArrayLoader;

set_error_handler(function (int $level, string $message): bool {
    throw new \ErrorException($message, 0, $level);
});

function typed($value)
{
    if (null === $value) {
        return ['n'];
    }
    if (is_bool($value)) {
        return ['b', $value];
    }
    if (is_int($value)) {
        return ['i', $value];
    }
    if (is_float($value)) {
        return ['f', var_export($value, true)];
    }
    if (is_string($value)) {
        return ['s', base64_encode($value)];
    }
    if (is_array($value)) {
        $pairs = [];
        foreach ($value as $k => $v) {
            $pairs[] = [is_int($k) ? $k : ['s', base64_encode($k)], typed($v)];
        }

        return ['a', $pairs];
    }
    throw new \LogicException('no typed form for '.get_debug_type($value));
}

// PHP's messages name the PHP file and line of a call, which depend on
// where the checkout is and which compiled templates do not have: the
// message without them.
function error(\Throwable $e): string
{
    $message = preg_replace('/, called in .*? on line \d+/', '', $e->getMessage());

    return base64_encode(sprintf('%s: %s', $e::class, $message));
}

function attributes(): StimulusAttributes
{
    return new StimulusAttributes(new Environment(new ArrayLoader()));
}

function private_call(string $method, array $arguments)
{
    $m = new \ReflectionMethod(StimulusAttributes::class, $method);

    return $m->invoke(attributes(), ...$arguments);
}

$out = ['php' => PHP_VERSION];

foreach ([
    'normalize_key' => ['normalizeKeyName', [
        'myValue', 'my"Key"', 'second"Key"', 'isEnabled', 'another-value', 'jsonValue',
        'bool-param', 'ABCDef', 'ABc', 'AB', 'aBC', 'aBcD', 'fooBAR', 'fooBARBaz',
        'HTMLParser', 'XMLHttpRequest', 'x1Y', 'a1B2c', '123abc', 'Snake_Case',
        'foo_bar-baz', 'already-kebab', '  lead', 'trail  ', 'a  b', 'a.b.c', '',
        '-', "\x7fab", "\xffAb", "\xc3\xa9lan", "\xc3\xa9 b", "tab\tSep", 'A', 'a',
        'ABCdEFg', 'ÀBc', '0', '42',
    ]],
    'normalize_controller' => ['normalizeControllerName', [
        'hello', '@symfony/ux-dropzone/dropzone', 'my_controller', '@@a', 'a@b',
        'a/b_c/d', '', '@', '/x', 'namespaced--other-controller',
    ]],
    'normalize_event' => ['normalizeEventName', [
        'click', 'baz', 'keydown.esc@document', 'vue:mount', '@foo/controller_1:baz',
        '@foo/controller_1:baz@document', ':x', 'a:b:c', 'my_ctrl/x:evt',
        "multi\nline:evt", "a_b:c\nd_e:f", 'x:', '', 'a_b',
    ]],
] as $name => [$method, $inputs]) {
    $out[$name] = array_map(
        fn (string $input) => [base64_encode($input), base64_encode(private_call($method, [$input]))],
        $inputs,
    );
}

$formatted = [];
foreach ([
    'string', '', 'é', 0, 42, -7, 1.5, 0.1 + 0.2, 1e25, -0.0, 1e-7, 100.0, true, false,
    null, [], [1, 2], ['a' => 1], ['é'], ['a' => ['b' => null]], [1 => 'x', 0 => 'y'],
    ['s' => 'a/b'], "\xff", [1.0, 0.5],
] as $value) {
    $formatted[] = [typed($value), base64_encode(private_call('getFormattedValue', [$value]))];
}
$out['formatted'] = $formatted;

$scenarios = [
    'int-like attribute names' => [
        ['addAttribute', '5', 'x'],
        ['addAttribute', 'data-y', '<b>'],
        ['addController', 'c'],
        ['addAttribute', '7', 'z'],
    ],
    'value types' => [
        ['addController', 'c', ['v' => [1, 2], 'o' => ['k' => 'é'], 'f' => 1.5, 'n' => null, 'z' => 0.1 + 0.2, 'b' => false, 'i' => 0]],
    ],
    'classes and outlets as given' => [
        ['addController', 'c', [], ['k' => 5, 'e' => '', 'q' => '"'], ['out_let/x' => '.s', 'n' => 3]],
    ],
    'int keys' => [
        ['addController', 'a', [0 => 'x'], [1 => 2], [2 => '.o']],
        ['addAction', 'a', 'go', null, [3 => 'p']],
    ],
    'action parameters' => [
        ['addAction', 'c', 'a', 'my_ctrl/x:evt', ['p' => null, 'q' => [], 'r' => ['k' => 'v']]],
    ],
    'event names' => [
        ['addAction', 'c', 'a', "multi\nline:evt"],
        ['addAction', 'c', 'b', ':x'],
        ['addAction', 'c_d', 'e<f', 'g&h'],
    ],
    'null target' => [
        ['addTarget', 'c', null],
    ],
    'targets replace' => [
        ['addTarget', 'c', 'one'],
        ['addTarget', 'c', 'two'],
        ['addTarget', 'd', '<x>'],
    ],
    'coerced arguments' => [
        ['addController', 123],
        ['addAction', 4.5, true],
        ['addAttribute', 1, 2],
    ],
    'html_attr names' => [
        ['addAttribute', 'é', 'v'],
        ['addAttribute', 'a b', 'w'],
        ['addAttribute', 'x"y', 'z'],
    ],
    'empty' => [],
    'null class' => [
        ['addController', 'c', [], ['k' => null]],
    ],
    'array outlet' => [
        ['addController', 'c', [], [], ['o' => ['x']]],
    ],
    'float and bool classes' => [
        ['addController', 'c', [], ['f' => 0.5, 't' => true, 'u' => false]],
    ],
    'controller twice' => [
        ['addController', 'c', ['a' => 1]],
        ['addController', 'c', ['a' => 2]],
    ],
    'type error: null controller' => [
        ['addController', null],
    ],
    'type error: string values' => [
        ['addController', 'c', 'x'],
    ],
    'type error: array action' => [
        ['addAction', 'c', []],
    ],
    'type error: int event' => [
        ['addAction', 'c', 'a', []],
    ],
];
$out['scenarios'] = [];
foreach ($scenarios as $name => $calls) {
    $attributes = attributes();
    $record = ['name' => $name, 'calls' => array_map(fn (array $call) => [$call[0], typed(array_slice($call, 1))], $calls)];
    try {
        foreach ($calls as $call) {
            $attributes->{$call[0]}(...array_slice($call, 1));
        }
        $record['string'] = base64_encode((string) $attributes);
        $record['array'] = typed($attributes->toArray());
        $record['escaped'] = typed($attributes->toEscapedArray());
        $record['iterated'] = typed(iterator_to_array($attributes));
    } catch (\Throwable $e) {
        $record['error'] = error($e);
    }
    $out['scenarios'][] = $record;
}

$templates = [
    'controller' => "<div {{ stimulus_controller('hello', {name: 'World', count: 3, data: {a: 1}}) }}></div>",
    'controller classes outlets' => "<div {{ stimulus_controller('@symfony/ux-dropzone/dropzone', {}, {loading: 'spin'}, {other: '.x'}) }}></div>",
    'named arguments' => "<div {{ stimulus_controller('a', controllerOutlets = {o: '#o'}) }}></div>",
    'action' => "<button {{ stimulus_action('hello', 'greet', 'click', {id: 5, flag: false}) }}></button>",
    'action without event' => "<button {{ stimulus_action('hello', 'greet') }}></button>",
    'target' => "<span {{ stimulus_target('hello', 'name output') }}></span>",
    'null target' => "<span {{ stimulus_target('hello') }}></span>",
    'chained filters' => "<div {{ stimulus_controller('a')|stimulus_controller('b', {x: 'y'})|stimulus_action('a', 'go')|stimulus_target('b', 't') }}></div>",
    'escaping' => "<div {{ stimulus_controller('a', {q: '\"<&>\\''}) }}></div>",
    'html_attr key' => "<div {{ stimulus_controller('a', {}, {'é b': 'x'}) }}></div>",
    'for loop' => "{% for k, v in stimulus_controller('a', {b: 'c'})|stimulus_action('a', 'd') %}{{ k }}={{ v }};{% endfor %}",
    'toArray' => "{{ stimulus_controller('a', {b: '<'}).toArray|keys|join(',') }}",
    'toEscapedArray' => "{{ stimulus_controller('a', {b: '<'}).toEscapedArray|join(',') }}",
    'same object' => "{% set s = stimulus_controller('a') %}{% set t = s|stimulus_target('a', 'x') %}{{ s }}|{{ t }}",
    'js autoescape' => "{% autoescape 'js' %}{{ stimulus_controller('a', {b: 'c d'}) }}{% endautoescape %}",
    'html_attr autoescape' => "{% autoescape 'html_attr' %}{{ stimulus_controller('a', {b: 'c d'}) }}{% endautoescape %}",
    'no autoescape' => "{% autoescape false %}{{ stimulus_controller('a', {b: '<'}) }}{% endautoescape %}",
    'escape filter' => "{{ stimulus_controller('a', {b: '<'})|e }}",
    'raw filter' => "{{ stimulus_controller('a', {b: '<'})|raw }}",
    'string concat' => "{{ ('<' ~ stimulus_controller('a')) }}",
    'action without name' => "{{ stimulus_action('a') }}",
    'filter on a string' => "{{ 'x'|stimulus_controller('a') }}",
    'filter without action' => "{{ stimulus_controller('a')|stimulus_action('a') }}",
    'values not an array' => "{{ stimulus_controller('a', 'b') }}",
    'controller name array' => "{{ stimulus_controller(['a']) }}",
    'missing controller name' => "{{ stimulus_controller() }}",
];
$out['templates'] = [];
foreach ($templates as $name => $template) {
    $twig = new Environment(new ArrayLoader(['index.twig' => $template]), ['cache' => false, 'strict_variables' => true]);
    $twig->addExtension(new StimulusTwigExtension(new StimulusHelper($twig)));
    $record = ['name' => $name, 'template' => base64_encode($template)];
    try {
        $record['output'] = base64_encode($twig->render('index.twig'));
    } catch (\Throwable $e) {
        $record['error'] = error($e);
    }
    $out['templates'][] = $record;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
}
