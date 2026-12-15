<?php

// Records filter_var($url, FILTER_VALIDATE_URL) for the URLs in
// a JSON list read from stdin (the "url" fields of
// crates/ux-toolkit/tests/data/filter_validate_url.json), so
// that KitManifest's homepage check has PHP's answers.
// Usage: php toolkit_filter_url.php < cases.json > filter_validate_url.json

$cases = json_decode(stream_get_contents(\STDIN), true, flags: \JSON_THROW_ON_ERROR);
$out = [];
foreach ($cases as $url) {
    $out[] = ['url' => $url, 'valid' => false !== filter_var($url, \FILTER_VALIDATE_URL)];
}
echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE)."\n";
