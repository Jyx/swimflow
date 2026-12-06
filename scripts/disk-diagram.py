#!/usr/bin/env python3
"""Turn a folder tree into a swimflow sunburst (.sbrst) or treemap (.tmap).

Every folder below FOLDER becomes a ring segment (or a rectangle with
``--format treemap``), nested according to the folders. The root circle is FOLDER itself, the top-level folders are its first
ring and their subfolders the next ones. By default a segment's value is the
folder's size in bytes; ``--files`` counts the regular files instead. The two
options are mutually exclusive. The label of a segment shows the folder name,
then the readable amount on the next line, such as ``Images`` over
``1.5 GB``. The numeric value stays in bytes, so the proportions remain true::

    ./disk-diagram.py ~/devel -o disk
    ./disk-diagram.py ~/devel --files --max-depth 2 -o files.sbrst
    ./disk-diagram.py ~/devel --format treemap -o disk.tmap

The treemap gives every top-level folder its own hue, lighter at each level
below it (``--no-color`` keeps the default colors). It shows the same data as nested rectangles whose areas follow the
values. It draws the readable amount from the label, not the raw number.

``--max-depth`` limits the folders in the diagram (the root is depth 0). The
value of a folder at that depth still covers everything below it, so the
numbers stay complete even where the tree is cut off. Hidden and generated
folders can be dropped by name with ``-x/--exclude``, which takes
comma-separated shell-style patterns and can be repeated::

    ./disk-diagram.py . -x '.git,node_modules,target' --max-depth 4 -o repo

Symbolic links are not followed or counted. An unreadable folder is reported
on standard error and skipped. A name that is not valid UTF-8 is written with
U+FFFD in place of the undecodable bytes.

The folders are read in parallel (``-j N``, default 8); the output is the same
for any N. The script needs nothing beyond Python 3.
"""

import argparse
import colorsys
import fnmatch
import os
import sys
from concurrent.futures import ThreadPoolExecutor


class Folder:
    """One folder, with the totals of everything below it."""

    __slots__ = ("name", "path", "depth", "size", "files", "children", "parent")

    def __init__(self, name, path, depth):
        self.name = name
        self.path = path
        self.depth = depth
        self.size = 0
        self.files = 0
        self.children = []
        self.parent = None


def patterns(values):
    """The patterns of repeated, comma-separated ``--exclude`` values."""
    return [p.strip() for value in values or [] for p in value.split(",") if p.strip()]


def excluded(name, patterns):
    return any(fnmatch.fnmatchcase(name, pattern) for pattern in patterns)


def listing(path):
    """``[(name, is_dir, size)]`` of a folder, in name order.

    Symbolic links are left out. A folder that cannot be read is reported and
    treated as empty.
    """
    items = []
    try:
        with os.scandir(path) as entries:
            for entry in entries:
                try:
                    if entry.is_symlink():
                        continue
                    if entry.is_dir(follow_symlinks=False):
                        items.append((entry.name, True, 0))
                    elif entry.is_file(follow_symlinks=False):
                        stat = entry.stat(follow_symlinks=False)
                        items.append((entry.name, False, stat.st_size))
                except OSError as err:
                    print(f"warning: {entry.path}: {err}", file=sys.stderr)
    except OSError as err:
        print(f"warning: {path}: {err}", file=sys.stderr)
    items.sort()
    return items


def measure(root, max_depth, exclude, jobs=8):
    """The folder tree under `root`, with sizes and file counts.

    Only folders up to `max_depth` are kept in the tree, but every folder is
    still read so that the totals of the kept ones are complete. The folders
    of one level are read by `jobs` threads at once, which is where the time
    goes on a big tree; the result does not depend on `jobs`.
    """
    absolute = os.path.abspath(root)
    name = os.path.basename(os.path.normpath(absolute)) or absolute
    top = Folder(name, absolute, 0)
    order = []
    frontier = [top]
    with ThreadPoolExecutor(max_workers=max(1, jobs)) as pool:
        while frontier:
            level = frontier
            frontier = []
            for folder, items in zip(level, pool.map(listing, [f.path for f in level])):
                for entry, is_dir, size in items:
                    if not is_dir:
                        folder.size += size
                        folder.files += 1
                    elif not excluded(entry, exclude):
                        child = Folder(entry, os.path.join(folder.path, entry), folder.depth + 1)
                        child.parent = folder
                        if child.depth <= max_depth:
                            folder.children.append(child)
                        frontier.append(child)
            order.extend(level)
    # Children come after their parents, so adding up backwards is complete.
    for folder in reversed(order):
        if folder.parent is not None:
            folder.parent.size += folder.size
            folder.parent.files += folder.files
    return top


def readable(text):
    """`text` as valid UTF-8, with undecodable filename bytes replaced.

    Folder and file names are decoded with ``surrogateescape``, so a name that
    is not valid UTF-8 arrives with lone surrogates. Those cannot be written
    as UTF-8, so they are shown as U+FFFD instead.
    """
    text = str(text)
    return text.encode("utf-8", "surrogateescape").decode("utf-8", "replace")


def quote(text):
    text = (
        readable(text)
        .replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("\n", "\\n")
        .replace("\t", "\\t")
        .replace("\r", "\\r")
    )
    return '"' + text + '"'


UNITS = ("B", "KB", "MB", "GB", "TB", "PB", "EB")


def size_text(size):
    """A size in bytes, scaled to a readable unit."""
    value = float(size)
    for unit in UNITS:
        if value < 1024 or unit == UNITS[-1]:
            if unit == "B":
                return f"{int(value)} B"
            return f"{value:.1f} {unit}"
        value /= 1024
    return f"{int(value)} B"


def files_text(count):
    return f"{count:,} file" if count == 1 else f"{count:,} files"


def label(node, metric):
    amount = size_text(node.size) if metric == "size" else files_text(node.files)
    return f"{node.name}\n{amount}"


# One hue (in degrees) per top-level folder, repeated when there are more.
HUES = (210, 130, 25, 280, 175, 50, 340, 95, 240, 5)


def shade(hue, depth, edge=False):
    """A hex color for a folder: its branch's hue, lighter the deeper it sits."""
    if edge:
        light, sat = 0.38, 0.45
    else:
        light, sat = min(0.80 + 0.05 * (depth - 1), 0.93), 0.60
    red, green, blue = colorsys.hls_to_rgb(hue / 360, light, sat)
    return "#%02x%02x%02x" % (round(red * 255), round(green * 255), round(blue * 255))


def source(root, metric, kind="sunburst", color=True):
    """The .sbrst or .tmap source (by `kind`) for a measured folder tree."""
    title = f"Disk usage of {root.name}" if metric == "size" else f"Files in {root.name}"
    out = [f"{kind} {quote(title)} {{"]
    if kind == "treemap":
        # The label already carries the readable amount; hide the raw value.
        out.append("  showvalue = false;")
    paint = kind == "treemap" and color
    out += [f"  root {quote(label(root, metric))}" + (' [color = "#f2f2f2"]' if paint else "") + ";", ""]

    def emit(node, indent, hue):
        value = node.size if metric == "size" else node.files
        attrs = f"label = {quote(label(node, metric))}"
        if paint:
            attrs += (
                f', color = "{shade(hue, node.depth)}"'
                f', linecolor = "{shade(hue, node.depth, edge=True)}"'
            )
        head = f"{indent}{quote(node.name)}: {value} [{attrs}]"
        if node.children:
            out.append(head + " {")
            for child in node.children:
                emit(child, indent + "  ", hue)
            out.append(indent + "}")
        else:
            out.append(head + ";")

    for number, child in enumerate(root.children):
        emit(child, "  ", HUES[number % len(HUES)])
    out.append("}")
    header = [
        "// Generated by scripts/disk-diagram.py.",
        "//",
        "// Each " + ("segment" if kind == "sunburst" else "rectangle") + " is a folder, with "
        + ("its size in bytes." if metric == "size" else "its number of files."),
        "// The label shows the folder name and the amount on the next line.",
        "",
    ]
    return "\n".join(header + out) + "\n"


def main(argv=None):
    parser = argparse.ArgumentParser(
        description="Write a folder tree as a swimflow sunburst (.sbrst) or "
        "treemap (.tmap).",
        epilog="Every folder becomes a ring segment or a rectangle; the value of a folder is "
        "its size in bytes or its number of files. Symbolic links are not followed.",
    )
    parser.add_argument("folder", metavar="FOLDER", help="the folder to scan")
    metric = parser.add_mutually_exclusive_group()
    metric.add_argument("--size", dest="metric", action="store_const", const="size",
                        help="use the size of a folder in bytes (default)")
    metric.add_argument("--files", dest="metric", action="store_const", const="files",
                        help="use the number of files in a folder")
    parser.set_defaults(metric="size")
    parser.add_argument("--format", choices=("sunburst", "treemap"), default="sunburst",
                        help="the diagram to write (default: %(default)s)")
    parser.add_argument("--no-color", dest="color", action="store_false",
                        help="treemap: leave the rectangles in the default colors "
                        "instead of one hue per top-level folder")
    parser.add_argument("-j", "--jobs", type=int, default=8, metavar="N",
                        help="folders to read at once (default: %(default)s; "
                        "1 reads them one by one)")
    parser.add_argument("--max-depth", type=int, default=3, metavar="N",
                        help="how many folder levels below FOLDER to draw "
                        "(default: %(default)s; the root is depth 0)")
    parser.add_argument("-x", "--exclude", action="append", metavar="PATTERNS",
                        help="skip folders whose name matches one of these "
                        "comma-separated patterns (* ? [...]); can be repeated")
    parser.add_argument("-o", "--output", metavar="FILE",
                        help="the file to write (default: standard output); '.sbrst' "
                        "or '.tmap' is added when FILE has no extension")
    args = parser.parse_args(argv)

    if not 1 <= args.max_depth <= 200:
        parser.error("--max-depth must be between 1 and 200")
    if not 1 <= args.jobs <= 64:
        parser.error("--jobs must be between 1 and 64")
    if not os.path.isdir(args.folder):
        parser.error(f"{args.folder} is not a directory")
    root = measure(args.folder, args.max_depth, patterns(args.exclude), args.jobs)
    if not root.children:
        parser.error(
            f"no subfolder below {args.folder} to draw (--max-depth {args.max_depth})"
        )

    text = source(root, args.metric, args.format, args.color)
    if args.output:
        extension = ".tmap" if args.format == "treemap" else ".sbrst"
        path = args.output if os.path.splitext(args.output)[1] else args.output + extension
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(text)
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
