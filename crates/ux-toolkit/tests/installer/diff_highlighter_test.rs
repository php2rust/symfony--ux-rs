//! Upstream: symfony/ux-toolkit tests/Installer/DiffHighlighterTest.php

use symfony_ux_toolkit::installer::DiffHighlighter;

/// A heredoc diff: its lines, each followed by a new line.
fn diff(lines: &[&str]) -> String {
    let mut diff = lines.join("\n");
    diff.push('\n');
    diff
}

#[test]
fn testShouldHighlightTheChangedPartOfModifiedLines() {
    let lines = DiffHighlighter.highlight(&diff(&[
        "@@ -1,2 +1,2 @@",
        " {%- props",
        "-    variant = 'outline',",
        "+    variant = 'default',",
        "",
    ]));

    assert_eq!(
        lines,
        [
            "<fg=cyan>@@ -1,2 +1,2 @@</>",
            " {%- props",
            "<fg=red>-    variant = '</><fg=red;options=reverse>outline</><fg=red>',</>",
            "<fg=green>+    variant = '</><fg=green;options=reverse>default</><fg=green>',</>",
        ]
    );
}

#[test]
fn testShouldNotHighlightTheSideWithoutChangedPart() {
    let lines = DiffHighlighter.highlight(&diff(&[
        "@@ -1 +1 @@",
        "-    base: \"test group/alert\",",
        "+    base: \"group/alert\",",
        "",
    ]));

    assert_eq!(
        lines,
        [
            "<fg=cyan>@@ -1 +1 @@</>",
            "<fg=red>-    base: \"</><fg=red;options=reverse>test </><fg=red>group/alert\",</>",
            "<fg=green>+    base: \"group/alert\",</>",
        ]
    );
}

#[test]
fn testShouldNotHighlightLinesWithNothingInCommon() {
    let lines = DiffHighlighter.highlight(&diff(&["@@ -1 +1 @@", "-foo", "+bar", ""]));

    assert_eq!(
        lines,
        [
            "<fg=cyan>@@ -1 +1 @@</>",
            "<fg=red>-foo</>",
            "<fg=green>+bar</>"
        ]
    );
}

#[test]
fn testShouldNotHighlightBlocksWithDifferentLineCounts() {
    let lines = DiffHighlighter.highlight(&diff(&[
        "@@ -1,2 +1 @@",
        "-foo = 1",
        "-foo = 2",
        "+foo = 3",
        "",
    ]));

    assert_eq!(
        lines,
        [
            "<fg=cyan>@@ -1,2 +1 @@</>",
            "<fg=red>-foo = 1</>",
            "<fg=red>-foo = 2</>",
            "<fg=green>+foo = 3</>",
        ]
    );
}

#[test]
fn testShouldHighlightEachBlockOfAHunkSeparately() {
    let lines = DiffHighlighter.highlight(&diff(&[
        "@@ -1,3 +1,3 @@",
        "-a = 1",
        "+a = 2",
        " b",
        "-c = 1",
        "+c = 2",
        "",
    ]));

    assert_eq!(
        lines,
        [
            "<fg=cyan>@@ -1,3 +1,3 @@</>",
            "<fg=red>-a = </><fg=red;options=reverse>1</>",
            "<fg=green>+a = </><fg=green;options=reverse>2</>",
            " b",
            "<fg=red>-c = </><fg=red;options=reverse>1</>",
            "<fg=green>+c = </><fg=green;options=reverse>2</>",
        ]
    );
}

#[test]
fn testShouldNotSplitMultibyteCharacters() {
    let lines = DiffHighlighter.highlight(&diff(&["@@ -1 +1 @@", "-passé", "+passè", ""]));

    assert_eq!(
        lines,
        [
            "<fg=cyan>@@ -1 +1 @@</>",
            "<fg=red>-pass</><fg=red;options=reverse>é</>",
            "<fg=green>+pass</><fg=green;options=reverse>è</>",
        ]
    );
}

#[test]
fn testShouldSkipTheHeaderAndEscapeTheContent() {
    let lines = DiffHighlighter.highlight(&diff(&[
        "diff --git a/local.html.twig b/recipe.html.twig",
        "index 1111111..2222222 100644",
        "--- a/local.html.twig",
        "+++ b/recipe.html.twig",
        "@@ -1,2 +1,2 @@",
        " <div>",
        "-<info>foo</info>",
        "+<info>bar</info>",
        "",
    ]));

    assert_eq!(
        lines,
        [
            "<fg=cyan>@@ -1,2 +1,2 @@</>",
            " \\<div\\>",
            "<fg=red>-\\<info\\></><fg=red;options=reverse>foo</><fg=red>\\</info\\></>",
            "<fg=green>+\\<info\\></><fg=green;options=reverse>bar</><fg=green>\\</info\\></>",
        ]
    );
}

#[test]
fn testShouldShowTheControlCharactersOfTheContent() {
    let lines = DiffHighlighter.highlight(
        "@@ -1 +1,3 @@\n \tfoo\r\n+bar\x1b[2K\x1b[1A\r\n+baz\rqux \u{202e}txt.php\n+\0\u{9b}\n",
    );

    assert_eq!(
        lines,
        [
            "<fg=cyan>@@ -1 +1,3 @@</>",
            " \tfoo\r",
            "<fg=green>+bar\\x1B[2K\\x1B[1A\r</>",
            "<fg=green>+baz\\x0Dqux \\u{202E}txt.php</>",
            "<fg=green>+\\x00\\x9B</>",
        ]
    );
}

#[test]
fn testShouldSayWhenBinaryFilesDiffer() {
    let lines = DiffHighlighter.highlight(&diff(&[
        "diff --git a/tmp/local.html.twig b/tmp/ux_toolkit_123",
        "index 1111111..2222222 100644",
        "Binary files a/tmp/local.html.twig and b/tmp/ux_toolkit_123 differ",
        "",
    ]));

    assert_eq!(lines, ["<fg=yellow>Binary files differ</>"]);
}
