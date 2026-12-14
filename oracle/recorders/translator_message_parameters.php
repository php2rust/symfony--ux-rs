<?php
// What symfony/ux-translator's message parameter extractors and
// TypeScript printer give for the data sets of upstream's
// tests/MessageParameters/*/*Test.php, and for more messages. A
// parameters array is a list of [key, parameter] pairs (the key as PHP
// has it: an int for a numeric name), so that its order stays. Each
// upstream entry also has `equals_expected`: whether the test's
// assertion (assertEquals for the extractors, assertSame for the
// printer) holds. (scripts/record.sh translator-message-parameters)
//
// Output: crates/ux-translator/tests/data/message_parameters.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/translator-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/ux_translator_autoload.php';

use Symfony\UX\Translator\MessageParameters\Extractor\IntlMessageParametersExtractor;
use Symfony\UX\Translator\MessageParameters\Extractor\MessageParametersExtractor;
use Symfony\UX\Translator\MessageParameters\Printer\TypeScriptMessageParametersPrinter;
use Symfony\UX\Translator\Tests\MessageParameters\IntlMessageParametersExtractorTest;
use Symfony\UX\Translator\Tests\MessageParameters\MessageParametersExtractorTest;
use Symfony\UX\Translator\Tests\Printer\TypeScriptMessageParametersPrinterTest;

// Their namespaces do not follow the PSR-4 paths of autoload-dev.
foreach (['Extractor/IntlMessageParametersExtractorTest', 'Extractor/MessageParametersExtractorTest', 'Printer/TypeScriptMessageParametersPrinterTest'] as $file) {
    require '/work/upstream/symfony/ux-translator/tests/MessageParameters/'.$file.'.php';
}

$pairs = static fn (array $parameters): array => array_map(
    static fn ($key) => [$key, $parameters[$key]],
    array_keys($parameters),
);

$extract = static function ($extractor, string $message) use ($pairs): array {
    try {
        return ['parameters' => $pairs($extractor->extract($message))];
    } catch (\Throwable $e) {
        return ['thrown' => ['class' => $e::class, 'message' => $e->getMessage()]];
    }
};

$out = ['intl' => [], 'message' => [], 'printer' => []];
foreach (['intl' => [IntlMessageParametersExtractorTest::class, new IntlMessageParametersExtractor()], 'message' => [MessageParametersExtractorTest::class, new MessageParametersExtractor()]] as $kind => [$test, $extractor]) {
    foreach ($test::provideExtract() as $name => [$message, $expected]) {
        $out[$kind][] = ['name' => 'data set #'.$name, 'message' => $message, 'equals_expected' => $expected == $extractor->extract($message)] + $extract($extractor, $message);
    }
}

$extraIntl = [
    'numeric names' => '{1} {2, number} {3, select, 1 {a} 2 {b} other {c}}',
    'same name twice' => '{a} {b, number} {a, date}',
    'time' => '{t, time, short}',
    'nested in plural' => '{n, plural, one {{who} has one} other {{who, select, me {I} other {They}} have #}}',
    'no brace' => 'Hello world',
    'invalid' => 'Hello {name',
    'invalid utf8' => "a\xff{b}",
];
foreach ($extraIntl as $name => $message) {
    $out['intl'][] = ['name' => $name, 'message' => $message] + $extract(new IntlMessageParametersExtractor(), $message);
}
$extraMessage = [
    'twice' => '%a% %a% {{ b }}',
    'not a word' => '%a b% {{b}} {{ b c }} %é%',
    'count in braces' => '{{ count }} %count%',
];
foreach ($extraMessage as $name => $message) {
    $out['message'][] = ['name' => $name, 'message' => $message] + $extract(new MessageParametersExtractor(), $message);
}

$printer = new TypeScriptMessageParametersPrinter();
foreach (TypeScriptMessageParametersPrinterTest::providePrint() as $name => [$parameters, $expected]) {
    $printed = $printer->print($parameters);
    $out['printer'][] = ['name' => 'data set #'.$name, 'parameters' => $pairs($parameters), 'printed' => $printed, 'equals_expected' => $expected === $printed];
}
foreach (['numeric values' => [7 => ['type' => 'string', 'values' => [1, 'x', 'other']]], 'only other' => ['a' => ['type' => 'string', 'values' => ['other']]], 'empty values' => ['a' => ['type' => 'string', 'values' => []]]] as $name => $parameters) {
    $out['printer'][] = ['name' => $name, 'parameters' => $pairs($parameters), 'printed' => $printer->print($parameters)];
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_INVALID_UTF8_SUBSTITUTE | \JSON_THROW_ON_ERROR), "\n";
