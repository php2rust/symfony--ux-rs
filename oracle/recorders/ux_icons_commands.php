<?php
// symfony/ux-icons' ux:icons:import, ux:icons:lock and ux:icons:search
// commands, run with
// CommandTester on an Iconify whose HTTP client is a MockHttpClient that
// answers from crates/ux-icons/tests/fixtures/iconify/api.json (the
// /collections answer; each set's icons: a /<prefix>.json request
// gets the icons it asks for, the others in "not_found"; an unknown set
// gets a 404; /search gives the names of "search" that contain the
// query, and a 500 for a set that has none). The local registry writes to a new temporary directory.
// (scripts/record.sh ux-icons-commands)
//
// Records, for each case: the status code, the display (not decorated)
// and the files the registry wrote (path relative to the icon directory
// => contents), after each run of the case.
//
// Output: crates/ux-icons/tests/data/commands.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/kernel-vendor/vendor/autoload.php';
// ux-icons is the root package of that install.
spl_autoload_register(static function (string $class): void {
    $prefix = 'Symfony\\UX\\Icons\\';
    if (str_starts_with($class, $prefix)) {
        require '/work/upstream/symfony/ux-icons/src/'.str_replace('\\', '/', substr($class, \strlen($prefix))).'.php';
    }
});

use Symfony\Component\Cache\Adapter\NullAdapter;
use Symfony\Component\Console\Output\OutputInterface;
use Symfony\Component\Console\Tester\CommandTester;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\Component\Finder\Finder;
use Symfony\Component\HttpClient\MockHttpClient;
use Symfony\Component\HttpClient\Response\JsonMockResponse;
use Symfony\Component\HttpClient\Response\MockResponse;
use Symfony\UX\Icons\Command\ImportIconCommand;
use Symfony\UX\Icons\Command\LockIconsCommand;
use Symfony\UX\Icons\Command\SearchIconCommand;
use Symfony\UX\Icons\IconFactory;
use Symfony\UX\Icons\IconFinderInterface;
use Symfony\UX\Icons\Iconify;
use Symfony\UX\Icons\Registry\LocalSvgIconRegistry;

$api = json_decode(file_get_contents('/work/crates/ux-icons/tests/fixtures/iconify/api.json'), true, flags: \JSON_THROW_ON_ERROR);

$iconify = static function () use ($api): Iconify {
    $client = new MockHttpClient(static function (string $method, string $url) use ($api) {
        $parts = parse_url($url);
        if ('/collections' === $parts['path']) {
            return new JsonMockResponse($api['collections']);
        }
        if ('/search' === $parts['path']) {
            parse_str($parts['query'] ?? '', $query);
            if (!isset($api['search'][$query['prefix']])) {
                return new MockResponse('500', ['http_code' => 500]);
            }
            $icons = [];
            foreach ($api['search'][$query['prefix']] as $name) {
                if (str_contains($name, $query['query'])) {
                    $icons[] = $query['prefix'].':'.$name;
                }
            }

            return new JsonMockResponse(['icons' => $icons, 'total' => \count($icons), 'limit' => 64, 'start' => 0]);
        }
        $prefix = substr($parts['path'], 1, -\strlen('.json'));
        if (!isset($api['sets'][$prefix])) {
            return new MockResponse('404', ['http_code' => 404]);
        }
        parse_str($parts['query'] ?? '', $query);
        $set = $api['sets'][$prefix];
        $data = ['prefix' => $prefix, 'icons' => []];
        $notFound = [];
        foreach (explode(',', $query['icons'] ?? '') as $name) {
            if (isset($set['icons'][$name])) {
                $data['icons'][$name] = ['body' => $set['icons'][$name]];
            } else {
                $notFound[] = $name;
            }
        }
        foreach (['width', 'height'] as $key) {
            if (isset($set[$key])) {
                $data[$key] = $set[$key];
            }
        }
        if ($notFound) {
            $data['not_found'] = $notFound;
        }

        return new JsonMockResponse($data);
    });

    return new Iconify(new NullAdapter(), new IconFactory(), 'https://iconify.test', $client);
};

$files = static function (string $dir): array {
    $files = [];
    if (is_dir($dir)) {
        foreach ((new Finder())->files()->in($dir)->sortByName() as $file) {
            $files[str_replace('\\', '/', $file->getRelativePathname())] = file_get_contents($file->getPathname());
        }
    }

    return $files;
};

$run = static function (CommandTester $tester, array $input, int $verbosity) use ($files, &$dir): array {
    $status = $tester->execute($input, ['decorated' => false, 'verbosity' => $verbosity]);

    return ['status' => $status, 'display' => $tester->getDisplay(), 'files' => $files($dir)];
};

$fs = new Filesystem();
$out = ['import' => [], 'lock' => [], 'search' => []];

$imports = [
    'can_import_icon' => ['uiw:dashboard'],
    'invalid_icon_name' => ['something'],
    'non_existent_icon_set' => ['something:invalid'],
    'non_existent_icon' => ['lucide:not-existing-icon'],
    'non_existent_icon_with_existent_one' => ['lucide:circle', 'lucide:not-existing-icon'],
    'two_sets_and_a_duplicate' => ['lucide:mail', 'uiw:dashboard', 'lucide:circle', 'lucide:mail'],
];
foreach ($imports as $case => $names) {
    $dir = sys_get_temp_dir().'/ux-icons-import-'.$case;
    $fs->remove($dir);
    $tester = new CommandTester(new ImportIconCommand($iconify(), new LocalSvgIconRegistry(new IconFactory(), $dir)));
    $out['import'][$case] = [$run($tester, ['names' => $names], OutputInterface::VERBOSITY_NORMAL)];
    $fs->remove($dir);
}

$finder = new class implements IconFinderInterface {
    public function icons(): iterable
    {
        yield from ['lucide:circle', 'flag:eu-4x3', 'iconamoon:3d-duotone', 'lucide:mail', 'og:twitter', 'lucide:not-there', 'user', 'a:b:c'];
    }
};
$locks = [
    // the runs of each case, on the same directory
    'import_found_icons' => [[[], OutputInterface::VERBOSITY_VERY_VERBOSE], [[], OutputInterface::VERBOSITY_NORMAL]],
    'force_import_found_icons' => [[[], OutputInterface::VERBOSITY_NORMAL], [['--force' => true], OutputInterface::VERBOSITY_VERBOSE]],
];
foreach ($locks as $case => $runs) {
    $dir = sys_get_temp_dir().'/ux-icons-lock-'.$case;
    $fs->remove($dir);
    $tester = new CommandTester(new LockIconsCommand(
        $iconify(),
        new LocalSvgIconRegistry(new IconFactory(), $dir),
        $finder,
        ['foo' => 'lucide:circle', 'bar' => 'lu:circle-off'],
        ['lu' => 'lucide'],
    ));
    foreach ($runs as [$input, $verbosity]) {
        $out['lock'][$case][] = $run($tester, $input, $verbosity);
    }
    $fs->remove($dir);
}

// [input, verbosity, interactive inputs (null: not interactive)]
$searches = [
    'one_set' => [['prefix' => 'lucide'], OutputInterface::VERBOSITY_NORMAL, null],
    'sets_matching_prefix' => [['prefix' => 'box'], OutputInterface::VERBOSITY_NORMAL, null],
    'sets_matching_name' => [['prefix' => 'ICONS'], OutputInterface::VERBOSITY_NORMAL, null],
    'no_set' => [['prefix' => 'nothing', 'name' => 'arrow'], OutputInterface::VERBOSITY_NORMAL, null],
    'search_all_pages' => [['prefix' => 'lucide', 'name' => 'arrow'], OutputInterface::VERBOSITY_NORMAL, ['yes']],
    'search_first_page' => [['prefix' => 'lucide', 'name' => 'arrow'], OutputInterface::VERBOSITY_NORMAL, ['no']],
    'search_one_page' => [['prefix' => 'lucide', 'name' => 'circle'], OutputInterface::VERBOSITY_NORMAL, null],
    'search_nothing_found' => [['prefix' => 'lucide', 'name' => 'zzz'], OutputInterface::VERBOSITY_NORMAL, null],
    'choose_set' => [['prefix' => 'box', 'name' => 'arrow'], OutputInterface::VERBOSITY_NORMAL, ['Boxicons Brands']],
    'exact_prefix' => [['prefix' => 'boxicons', 'name' => 'arrow'], OutputInterface::VERBOSITY_NORMAL, null],
    'search_error' => [['prefix' => 'uiw', 'name' => 'arrow'], OutputInterface::VERBOSITY_NORMAL, null],
    'search_error_verbose' => [['prefix' => 'uiw', 'name' => 'arrow'], OutputInterface::VERBOSITY_VERBOSE, null],
    'ask_prefix' => [[], OutputInterface::VERBOSITY_NORMAL, ['flag']],
];
foreach ($searches as $case => [$input, $verbosity, $inputs]) {
    $tester = new CommandTester(new SearchIconCommand($iconify()));
    if (null !== $inputs) {
        $tester->setInputs($inputs);
    }
    $status = $tester->execute($input, ['decorated' => false, 'verbosity' => $verbosity, 'interactive' => null !== $inputs]);
    $out['search'][$case] = ['status' => $status, 'display' => $tester->getDisplay()];
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE)."\n";
