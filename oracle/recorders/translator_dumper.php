<?php
// What symfony/ux-translator's TranslationsDumper writes for the cases of
// upstream's tests/TranslationsDumperTest.php: for each case its
// catalogues (locale, fallback locale and messages by domain, as
// [key, value] pairs, so that int keys and the order stay), the dump()
// options, and the files it writes (index.js, index.d.ts, null when
// missing) or what it throws. testDumpTranslationIdentifierWithInvalidUtf8
// has an id that JSON cannot hold: its catalogue is `null` here and the
// port's test makes it. (scripts/record.sh translator-dumper)
//
// Output: crates/ux-translator/tests/data/translations_dumper.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/translator-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/ux_translator_autoload.php';

use Symfony\Component\Filesystem\Filesystem;
use Symfony\Component\Translation\Loader\ArrayLoader;
use Symfony\Component\Translation\MessageCatalogue;
use Symfony\Component\Translation\Translator;
use Symfony\UX\Translator\MessageParameters\Extractor\IntlMessageParametersExtractor;
use Symfony\UX\Translator\MessageParameters\Extractor\MessageParametersExtractor;
use Symfony\UX\Translator\MessageParameters\Printer\TypeScriptMessageParametersPrinter;
use Symfony\UX\Translator\Tests\TranslationsDumperTest;
use Symfony\UX\Translator\TranslationsDumper;

$pairs = static fn (array $array): array => array_map(static fn ($key) => [$key, $array[$key]], array_keys($array));

$catalogues = (new \ReflectionMethod(TranslationsDumperTest::class, 'getMessageCatalogues'))->invoke(null);

$describe = static fn (array $catalogues): array => array_map(static fn (MessageCatalogue $catalogue): array => [
    'locale' => $catalogue->getLocale(),
    'fallback' => $catalogue->getFallbackCatalogue()?->getLocale(),
    // The raw messages (all() merges each `+intl-icu` domain into its domain).
    'messages' => array_map(static fn ($pair) => [$pair[0], $pairs($pair[1])], $pairs((new \ReflectionProperty(MessageCatalogue::class, 'messages'))->getValue($catalogue))),
], $catalogues);

$dir = sys_get_temp_dir().'/sf_ux_translator/'.uniqid('translations', true);
$run = static function (string $name, array $catalogues, array $options, bool $describeCatalogues = true) use ($describe, $dir): array {
    $fs = new Filesystem();
    $fs->remove($dir);
    $entry = ['name' => $name, 'catalogues' => $describeCatalogues ? $describe($catalogues) : null, 'options' => $options];
    try {
        (new TranslationsDumper(new MessageParametersExtractor(), new IntlMessageParametersExtractor(), new TypeScriptMessageParametersPrinter(), $fs))
            ->dump($catalogues, $dir, ...$options);
        foreach (['index.js', 'index.d.ts'] as $file) {
            $entry['files'][$file] = is_file($dir.'/'.$file) ? file_get_contents($dir.'/'.$file) : null;
        }
    } catch (\Throwable $e) {
        $entry['thrown'] = ['class' => $e::class, 'message' => $e->getMessage()];
    }
    $fs->remove($dir);

    return $entry;
};

$out = [];
$out[] = $run('testDump', $catalogues, []);
$out[] = $run('testShouldNotDumpTypeScriptTypes', $catalogues, ['dumpTypeScript' => false]);
foreach (TranslationsDumperTest::translationIdentifierProvider() as $name => [$id]) {
    if (str_ends_with($name, ' js')) {
        $out[] = $run('testDumpTranslationIdentifier '.substr($name, 0, -3), [new MessageCatalogue('en', ['messages' => [$id => 'Translated message']])], []);
    }
}
$out[] = $run('testDumpTranslationIdentifierWithInvalidUtf8', [new MessageCatalogue('en', ['messages' => ["caf\xE9" => 'Translated message']])], [], false);
$out[] = $run('testDumpWithExcludedDomains', $catalogues, ['excludedDomains' => ['foobar']]);
$out[] = $run('testDumpIncludedDomains', $catalogues, ['includedDomains' => ['messages']]);
$out[] = $run('testSetBothIncludedAndExcludedDomains', $catalogues, ['includedDomains' => ['foobar'], 'excludedDomains' => ['messages']]);
$out[] = $run('testSetBothExcludedAndIncludedDomains', $catalogues, ['includedDomains' => ['messages'], 'excludedDomains' => ['foobar']]);
foreach (TranslationsDumperTest::keysPatternProvider() as $name => [$patterns]) {
    $out[] = $run('testDumpWithKeysPatterns '.$name, $catalogues, ['keysPatterns' => $patterns]);
}
$translator = new Translator('de_AT');
$translator->addLoader('array', new ArrayLoader());
$translator->addResource('array', ['symfony.great' => 'Symfony ist großartig!'], 'de');
$translator->addResource('array', ['symfony.great' => 'Symfony ist leiwand!'], 'de_AT');
$out[] = $run('testDumpParentLocaleFallback', [$translator->getCatalogue('de_AT'), $translator->getCatalogue('de')], []);

// More cases: messages that the extractors reject, odd patterns.
$out[] = $run('invalid intl message', [new MessageCatalogue('en', ['messages+intl-icu' => ['a' => 'Hello {name']])], []);
$out[] = $run('invalid regex pattern', $catalogues, ['keysPatterns' => ['a(']]);
$out[] = $run('star pattern', $catalogues, ['keysPatterns' => ['*', '!symfony.*']]);
$out[] = $run('trimmed and duplicate patterns', $catalogues, ['keysPatterns' => [' symfony.great ', 'symfony.great', "\tapples.count.0\n"]]);
$out[] = $run('numeric ids and locales', [new MessageCatalogue('en', ['messages' => ['123' => 'a %b%', '7' => 'c', 'x' => '{{ y }}']]), new MessageCatalogue('pt_BR', ['messages' => ['7' => 'd'], 'other+intl-icu' => ['7' => '{n, select, 1 {one} other {x}}']])], []);
$out[] = $run('same id in two domains and locales', [new MessageCatalogue('en', ['b' => ['k' => '%x%'], 'a' => ['k' => 'y']]), new MessageCatalogue('fr', ['a' => ['k' => '%z%'], 'b' => ['k' => 'w']])], []);

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
