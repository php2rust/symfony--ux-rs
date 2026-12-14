<?php
// What symfony/ux-translator's IntlMessageParser gives for the messages of
// upstream's tests/Intl/IntlMessageParserTest.php (provideParse and
// testParseWithUnclosedBracket), and for more messages that take the
// other paths of the parser (styles, skeletons, offsets, escapes, errors,
// what PHP throws). Each entry: the message, `parse()` as JSON (a
// Location as {start, end} of {offset, line, column}) or the class and
// message of what it throws, and for upstream's cases whether
// `assertEquals($expected, parse())` holds. (scripts/record.sh
// translator-intl)
//
// Output: crates/ux-translator/tests/data/intl_message_parser.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/translator-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/ux_translator_autoload.php';

use Symfony\UX\Translator\Intl\ErrorKind;
use Symfony\UX\Translator\Intl\IntlMessageParser;
use Symfony\UX\Translator\Intl\Location;
use Symfony\UX\Translator\Intl\Position;
use Symfony\UX\Translator\Tests\Intl\IntlMessageParserTest;

$parse = static function (string $message): array {
    try {
        return ['result' => json_decode(json_encode((new IntlMessageParser($message))->parse(), \JSON_THROW_ON_ERROR), true)];
    } catch (\Throwable $e) {
        return ['thrown' => ['class' => $e::class, 'message' => $e->getMessage()]];
    }
};

$cases = [];
foreach (IntlMessageParserTest::provideParse() as $name => [$message, $expected]) {
    $cases[] = ['name' => $name, 'message' => $message, 'equals_expected' => $expected == (new IntlMessageParser($message))->parse()] + $parse($message);
}
$message = 'Hello {name!';
$expected = [
    'val' => null,
    'err' => [
        'kind' => ErrorKind::MALFORMED_ARGUMENT,
        'location' => new Location(new Position(6, 1, 7), new Position(11, 1, 12)),
        'message' => 'Hello {name!',
    ],
];
$cases[] = ['name' => 'unclosed bracket', 'message' => $message, 'equals_expected' => $expected == (new IntlMessageParser($message))->parse()] + $parse($message);

$extra = [
    'number' => '{n, number}',
    'number style' => '{n, number, percent}',
    'number skeleton' => '{n, number, ::currency/EUR}',
    'date' => '{d, date}',
    'date style' => '{d, date, short}',
    'date skeleton' => '{d, date, ::yyyyMMdd}',
    'time skeleton' => '{t, time, ::jmm}',
    'empty style' => '{n, number, }',
    'select' => '{g, select, male {He} female {She} other {They}}',
    'select numeric keys' => '{g, select, 1 {one} 2 {two} other {many}}',
    'plural offset' => '{n, plural, offset:1 =0 {none} one {# item} other {# items}}',
    'selectordinal' => '{n, selectordinal, one {#st} two {#nd} few {#rd} other {#th}}',
    'nested' => '{a, plural, one {{b, select, x {X} other {Y}}} other {Z}}',
    'escaped braces' => "It''s '{'literal'}' text",
    'quote in plural' => "{n, plural, one {'#' is #} other {# '#'}}",
    'apostrophe alone' => "I'm here",
    'tags' => 'Hello <b>{name}</b>!',
    'left angle' => 'a < b {x}',
    'multi line' => "line one\nline {two}\nthree",
    'emoji argument' => '😊 {name} 😊',
    'combining marks' => "e\u{301} {x}",
    'zero identifier' => '{0}',
    'numeric identifier' => '{1}',
    'empty argument' => '{}',
    'space argument' => '{ }',
    'unclosed argument' => '{name',
    'unclosed argument space' => '{name ',
    'bad type' => '{n, foo}',
    'missing type' => '{n, }',
    'missing other' => '{n, plural, one {x}}',
    'missing other select' => '{g, select, a {x}}',
    'duplicate selector' => '{n, plural, one {x} one {y} other {z}}',
    'bad offset' => '{n, plural, offset:x other {y}}',
    'offset no colon' => '{n, plural, offset 1 other {y}}',
    'offset overflow' => '{n, plural, offset:99999999999999999999 other {y}}',
    'plural no options' => '{n, plural}',
    'plural option no brace' => '{n, plural, one x other {y}}',
    'plural unclosed option' => '{n, plural, one {x other {y}}',
    'unclosed style quote' => "{n, number, 'abc}",
    'unmatched closing brace' => 'a } b',
    'pound outside plural' => 'a # b',
    'invalid utf8' => "a\xff{b}",
    'empty' => '',
    'only spaces' => '   ',
];
foreach ($extra as $name => $message) {
    $cases[] = ['name' => $name, 'message' => $message] + $parse($message);
}

echo json_encode($cases, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_INVALID_UTF8_SUBSTITUTE | \JSON_THROW_ON_ERROR), "\n";
