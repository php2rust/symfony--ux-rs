<?php
// The Twig templates of symfony/ux-turbo's kernel tests: the data
// providers of tests/Bridge/Mercure/MercureStreamSourceRendererTest.php
// and TurboStreamListenRendererTest.php, and the templates their other
// methods render, each rendered by the booted FrameworkAppKernel (test,
// debug) as the tests render them. (scripts/record.sh turbo-templates)
//
// Records:
// - "templates": [null, source] of every template, for build.rs (the
//   strings the tests give createTemplate());
// - "cases": by "Class::provider", the cases as [name, source, context
//   (the provider's context, with the Book fixture as {"Book": id}),
//   expected (the provider's), rendered (by the kernel, or the class and
//   message of what it threw)].
//
// Output: crates/ux-turbo/tests/data/create_template.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/turbo-kernel-vendor/vendor/autoload.php';

use Symfony\UX\Turbo\Tests\Bridge\Mercure\MercureStreamSourceRendererTest;
use Symfony\UX\Turbo\Tests\Bridge\Mercure\TurboStreamListenRendererTest;
use Symfony\UX\Turbo\Tests\Fixtures\Book;
use Symfony\UX\Turbo\Tests\Kernel\FrameworkAppKernel;

$project = '/work/upstream/symfony/ux-turbo';
spl_autoload_register(static function (string $class) use ($project): void {
    foreach (['Symfony\\UX\\Turbo\\Tests\\' => $project.'/tests/', 'Symfony\\UX\\Turbo\\' => $project.'/src/'] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});
// The PHPUnit classes the test classes extend are not installed: the
// recorder only calls their static providers.
if (!class_exists(\PHPUnit\Framework\TestCase::class)) {
    eval('namespace PHPUnit\Framework; abstract class TestCase {}');
}

$kernel = new FrameworkAppKernel('test', true);
$kernel->boot();
$twig = $kernel->getContainer()->get('test.service_container')->get('twig');

$templates = [];
$cases = [];
$context = static fn (array $context): array => array_map(
    static fn ($value) => $value instanceof Book ? ['Book' => $value->id] : $value,
    $context,
);
$render = static function (string $source, array $context) use ($twig): string|array {
    try {
        return $twig->createTemplate($source)->render($context);
    } catch (\Throwable $e) {
        return [get_class($e), $e->getMessage()];
    }
};
$providers = [
    [MercureStreamSourceRendererTest::class, 'provideTestCases'],
    [MercureStreamSourceRendererTest::class, 'provideProtocolV1TestCases'],
    [TurboStreamListenRendererTest::class, 'provideTestCases'],
    [MercureStreamSourceRendererTest::class, 'provideSubscribeTestCases'],
];
foreach ($providers as [$class, $method]) {
    $key = substr($class, strrpos($class, '\\') + 1).'::'.$method;
    foreach ($class::$method() as $name => [$source, $vars, $expected]) {
        $templates[$source] = [null, $source];
        $cases[$key][] = [(string) $name, $source, $context($vars), $expected, $render($source, $vars)];
    }
}
// The providers without a context: [template, expected].
foreach (['provideInvalidAttributes', 'provideSubscribeWithProtocolV1TestCases'] as $method) {
    foreach (MercureStreamSourceRendererTest::$method() as $name => [$source, $expected]) {
        $templates[$source] = [null, $source];
        $cases['MercureStreamSourceRendererTest::'.$method][] = [(string) $name, $source, [], $expected, $render($source, [])];
    }
}
// The templates of the methods without a provider.
$others = [
    'MercureStreamSourceRendererTest::testRenderTurboStreamFromFollowsTheHubProtocol' => "{{ turbo_stream_from('Symfony\\\\UX\\\\Turbo\\\\Tests\\\\Fixtures\\\\Book') }}",
    'MercureStreamSourceRendererTest::testRenderTurboStreamFromRejectsSubscribeWithoutPrivate' => "{{ turbo_stream_from('chat', transport='legacy', subscribe=['chat', 'news']) }}",
    'MercureStreamSourceRendererTest::testRenderTurboStreamFromMergesTheGrantsOfSeveralPrivateStreamSources' => "{{ turbo_stream_from('chat', private=true, transport='legacy') }}{{ turbo_stream_from('news', private=true, transport='legacy') }}",
    'TurboStreamListenRendererTest::testRenderTurboStreamListenDoesNotSupportProtocolV1' => "{{ turbo_stream_listen('a_topic', 'v1') }}",
];
foreach ($others as $key => $source) {
    $templates[$source] = [null, $source];
    $cases[$key][] = ['', $source, [], null, $render($source, [])];
}
$kernel->shutdown();

echo json_encode([
    'templates' => array_values($templates),
    'cases' => $cases,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
