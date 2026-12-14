<?php
// symfony/ux-react's ReactReplaceProcessEnvAssetCompiler, which upstream
// does not test: supports() for the package's render_controller.js and
// another file, and compile() in debug and not, on contents with no, one
// and two `process.env.NODE_ENV`. (scripts/record.sh react-replace-process-env)
//
// Output: crates/ux-react/tests/data/replace_process_env.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/react-kernel-vendor/vendor/autoload.php';
require '/work/upstream/symfony/ux-react/src/AssetMapper/ReactReplaceProcessEnvAssetCompiler.php';

use Symfony\Component\AssetMapper\AssetMapperInterface;
use Symfony\Component\AssetMapper\MappedAsset;
use Symfony\UX\React\AssetMapper\ReactReplaceProcessEnvAssetCompiler;

$assetMapper = new class implements AssetMapperInterface {
    public function getAsset(string $logicalPath): ?MappedAsset { return null; }
    public function allAssets(): iterable { return []; }
    public function getAssetFromSourcePath(string $sourcePath): ?MappedAsset { return null; }
    public function getPublicPath(string $logicalPath): ?string { return null; }
};

$dist = realpath('/work/upstream/symfony/ux-react/assets/dist');
$out = ['supports' => [], 'compile' => []];
foreach (['render_controller.js', 'loader.js'] as $file) {
    $asset = new MappedAsset($file, $dist.'/'.$file);
    $out['supports'][$file] = (new ReactReplaceProcessEnvAssetCompiler(true))->supports($asset);
}
$contents = [
    'none' => 'const a = 1;',
    'one' => 'if (process.env.NODE_ENV !== "production") {}',
    'two' => 'process.env.NODE_ENV; process.env.NODE_ENVx process.env.NODE_EN',
];
foreach ($contents as $name => $content) {
    foreach ([true, false] as $debug) {
        $asset = new MappedAsset('render_controller.js', $dist.'/render_controller.js');
        $out['compile'][] = [$name, $debug, $content, (new ReactReplaceProcessEnvAssetCompiler($debug))->compile($content, $asset, $assetMapper)];
    }
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
