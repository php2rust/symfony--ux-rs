<?php
// symfony/ux-icons' WarmIconCacheOnAssetCompileListener: what it writes
// to a PreAssetsCompileEvent's output, around IconCacheWarmer::warm()
// (scripts/record.sh ux-icons-warm-listener). The warmer reads the icons
// of a finder from a LocalSvgIconRegistry (a new temporary directory with
// "a.svg") through a CacheIconRegistry on an ArrayAdapter.
//
// - "warm": the finder gives "a" and "missing" (an
//   IconNotFoundException, which the warmer passes to its failure
//   callback): the output.
// - "error": the finder throws a RuntimeException: the output so far and
//   the error as "Class: message".
//
// Output: crates/ux-icons/tests/data/warm_listener.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
$work = getenv('ORACLE_WORK') ?: '/work';
require $work.'/upstream/kernel-vendor/vendor/autoload.php';
// ux-icons is the root package of that install.
spl_autoload_register(static function (string $class) use ($work): void {
    $prefix = 'Symfony\\UX\\Icons\\';
    if (str_starts_with($class, $prefix)) {
        require $work.'/upstream/symfony/ux-icons/src/'.str_replace('\\', '/', substr($class, \strlen($prefix))).'.php';
    }
});

use Symfony\Component\AssetMapper\Event\PreAssetsCompileEvent;
use Symfony\Component\Cache\Adapter\ArrayAdapter;
use Symfony\Component\Console\Output\BufferedOutput;
use Symfony\UX\Icons\EventListener\WarmIconCacheOnAssetCompileListener;
use Symfony\UX\Icons\IconCacheWarmer;
use Symfony\UX\Icons\IconFinderInterface;
use Symfony\UX\Icons\Registry\CacheIconRegistry;
use Symfony\UX\Icons\Registry\LocalSvgIconRegistry;

final class ListFinder implements IconFinderInterface
{
    public function __construct(private ?array $icons)
    {
    }

    public function icons(): iterable
    {
        if (null === $this->icons) {
            throw new \RuntimeException('The icon list is not readable.');
        }

        yield from $this->icons;
    }
}

$dir = sys_get_temp_dir().'/ux-icons-warm-'.bin2hex(random_bytes(4));
mkdir($dir);
file_put_contents($dir.'/a.svg', '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 0h24v24H0z"/></svg>');

$cases = ['warm' => ['a', 'missing'], 'error' => null];
$out = [];
foreach ($cases as $name => $icons) {
    $registry = new CacheIconRegistry(new LocalSvgIconRegistry(new Symfony\UX\Icons\IconFactory(), $dir), new ArrayAdapter());
    $listener = new WarmIconCacheOnAssetCompileListener(new IconCacheWarmer($registry, new ListFinder($icons)));
    $output = new BufferedOutput();
    $record = ['name' => $name];
    try {
        $listener(new PreAssetsCompileEvent($output));
    } catch (\Throwable $e) {
        $record['error'] = $e::class.': '.$e->getMessage();
    }
    $record['output'] = $output->fetch();
    $out[] = $record;
}
unlink($dir.'/a.svg');
rmdir($dir);

echo json_encode(['php' => \PHP_VERSION, 'cases' => $out], \JSON_UNESCAPED_SLASHES | \JSON_PRETTY_PRINT | \JSON_THROW_ON_ERROR), "\n";
