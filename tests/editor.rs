//! Neovim editor support.
//!
//! The Vimscript files are checked structurally even when Neovim is absent.
//! If `nvim` is installed, every example is opened headlessly to verify
//! filetype detection and the commentstring, and a representative set of
//! syntax groups is verified in the per-type fixtures
//! `tests/fixtures/syntax_highlight.<ext>`.

use std::path::{Path, PathBuf};
use std::process::Command;

/// One diagram type and its Neovim wiring.
struct TypeSpec {
    /// The filetype name; also the stem of the editor files and the prefix of
    /// the syntax groups.
    ft: &'static str,
    /// The extensions mapped to the filetype, without the dot. The first one
    /// is also the fixture extension.
    extensions: &'static [&'static str],
    /// The syntax groups (`<ft><Group>`) the syntax file must define.
    groups: &'static [&'static str],
    /// Representative checks (line, column, group) in
    /// `tests/fixtures/syntax_highlight.<first extension>`.
    cases: &'static [(usize, usize, &'static str)],
}

const TYPES: &[TypeSpec] = &[
    TypeSpec {
        ft: "actdiag",
        extensions: &["diag", "actdiag"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Operator",
            "Delimiter",
            "Number",
            "String",
            "TripleString",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "actdiagComment"),
            (2, 1, "actdiagComment"),
            (3, 1, "actdiagComment"),
            (5, 1, "actdiagKeyword"),
            (6, 3, "actdiagKeyword"),
            (7, 14, "actdiagAttribute"),
            (7, 22, "actdiagString"),
            (8, 11, "actdiagAttribute"),
            (8, 19, "actdiagString"),
            (12, 5, "actdiagOperator"),
            (12, 24, "actdiagTripleString"),
            (13, 1, "actdiagTripleString"),
            (17, 17, "actdiagNumber"),
            (19, 1, "actdiagKeyword"),
        ],
    },
    TypeSpec {
        ft: "sequence",
        extensions: &["seq", "seqdiag", "sdiag"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Operator",
            "Delimiter",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "sequenceComment"),
            (2, 1, "sequenceComment"),
            (3, 1, "sequenceComment"),
            (5, 1, "sequenceKeyword"),
            (5, 10, "sequenceString"),
            (6, 3, "sequenceKeyword"),
            (6, 24, "sequenceKeyword"),
            (7, 33, "sequenceAttribute"),
            (7, 41, "sequenceString"),
            (7, 64, "sequenceConstant"),
            (8, 10, "sequenceOperator"),
            (9, 7, "sequenceOperator"),
            (10, 10, "sequenceOperator"),
            (11, 7, "sequenceOperator"),
            (12, 8, "sequenceKeyword"),
            (15, 3, "sequenceKeyword"),
            (21, 1, "sequenceDelimiter"),
        ],
    },
    TypeSpec {
        ft: "tree",
        extensions: &["tree", "treediag"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Operator",
            "Delimiter",
            "Number",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "treeComment"),
            (2, 1, "treeComment"),
            (3, 1, "treeComment"),
            (5, 1, "treeKeyword"),
            (5, 6, "treeString"),
            (6, 3, "treeAttribute"),
            (6, 17, "treeConstant"),
            (7, 12, "treeConstant"),
            (8, 3, "treeKeyword"),
            (8, 27, "treeString"),
            (8, 46, "treeConstant"),
            (10, 14, "treeAttribute"),
            (11, 22, "treeAttribute"),
            (11, 41, "treeConstant"),
            (13, 9, "treeOperator"),
            (13, 29, "treeConstant"),
            (13, 37, "treeAttribute"),
            (13, 44, "treeConstant"),
            (14, 24, "treeNumber"),
            (14, 45, "treeConstant"),
            (15, 19, "treeConstant"),
            (16, 9, "treeAttribute"),
            (17, 1, "treeDelimiter"),
        ],
    },
    TypeSpec {
        ft: "bst",
        extensions: &["bst", "bstdiag"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Operator",
            "Delimiter",
            "Number",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "bstComment"),
            (2, 1, "bstComment"),
            (3, 1, "bstComment"),
            (5, 1, "bstKeyword"),
            (5, 5, "bstString"),
            (6, 3, "bstAttribute"),
            (6, 17, "bstConstant"),
            (7, 3, "bstAttribute"),
            (7, 12, "bstConstant"),
            (8, 3, "bstKeyword"),
            (8, 8, "bstNumber"),
            (8, 12, "bstAttribute"),
            (8, 20, "bstString"),
            (9, 3, "bstNumber"),
            (9, 7, "bstAttribute"),
            (10, 5, "bstNumber"),
            (10, 9, "bstAttribute"),
            (10, 15, "bstAttribute"),
            (10, 27, "bstString"),
            (11, 9, "bstAttribute"),
            (13, 3, "bstNumber"),
            (13, 7, "bstAttribute"),
            (13, 16, "bstAttribute"),
            (13, 22, "bstString"),
            (14, 5, "bstNumber"),
            (15, 5, "bstNumber"),
            (15, 9, "bstAttribute"),
            (15, 17, "bstString"),
            (17, 6, "bstOperator"),
            (17, 13, "bstAttribute"),
            (17, 25, "bstConstant"),
            (17, 33, "bstAttribute"),
            (18, 13, "bstAttribute"),
            (18, 20, "bstNumber"),
            (18, 27, "bstAttribute"),
            (19, 9, "bstAttribute"),
            (19, 17, "bstConstant"),
            (20, 1, "bstDelimiter"),
        ],
    },
    TypeSpec {
        ft: "treemap",
        extensions: &["tmap", "treemap"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Operator",
            "Delimiter",
            "Number",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "treemapComment"),
            (2, 1, "treemapComment"),
            (3, 1, "treemapComment"),
            (5, 1, "treemapKeyword"),
            (5, 9, "treemapString"),
            (6, 3, "treemapKeyword"),
            (6, 26, "treemapString"),
            (7, 3, "treemapAttribute"),
            (7, 11, "treemapNumber"),
            (9, 3, "treemapKeyword"),
            (9, 8, "treemapString"),
            (10, 10, "treemapOperator"),
            (10, 12, "treemapNumber"),
            (10, 18, "treemapKeyword"),
            (12, 16, "treemapNumber"),
            (15, 17, "treemapAttribute"),
            (15, 29, "treemapConstant"),
            (16, 1, "treemapDelimiter"),
        ],
    },
    TypeSpec {
        ft: "venn",
        extensions: &["venn"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Operator",
            "Delimiter",
            "Number",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "vennComment"),
            (2, 1, "vennComment"),
            (3, 1, "vennComment"),
            (5, 1, "vennKeyword"),
            (5, 6, "vennString"),
            (6, 3, "vennKeyword"),
            (6, 27, "vennString"),
            (7, 3, "vennAttribute"),
            (7, 10, "vennNumber"),
            (9, 3, "vennKeyword"),
            (10, 11, "vennOperator"),
            (10, 13, "vennNumber"),
            (10, 16, "vennOperator"),
            (10, 19, "vennKeyword"),
            (12, 9, "vennNumber"),
            (13, 24, "vennConstant"),
            (13, 39, "vennConstant"),
            (14, 1, "vennDelimiter"),
        ],
    },
    TypeSpec {
        ft: "euler",
        extensions: &["elr"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Operator",
            "Delimiter",
            "Number",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "eulerComment"),
            (2, 1, "eulerComment"),
            (3, 1, "eulerComment"),
            (5, 1, "eulerKeyword"),
            (5, 7, "eulerString"),
            (6, 3, "eulerKeyword"),
            (6, 23, "eulerString"),
            (7, 3, "eulerAttribute"),
            (7, 10, "eulerNumber"),
            (11, 13, "eulerOperator"),
            (11, 15, "eulerNumber"),
            (11, 17, "eulerOperator"),
            (17, 21, "eulerKeyword"),
            (20, 3, "eulerString"),
            (22, 3, "eulerKeyword"),
            (25, 3, "eulerKeyword"),
            (26, 11, "eulerAttribute"),
            (26, 19, "eulerConstant"),
            (26, 35, "eulerConstant"),
            (27, 1, "eulerDelimiter"),
        ],
    },
    TypeSpec {
        ft: "sankey",
        extensions: &["skey", "sankey"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Operator",
            "Delimiter",
            "Number",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "sankeyComment"),
            (2, 1, "sankeyComment"),
            (3, 1, "sankeyComment"),
            (5, 1, "sankeyKeyword"),
            (5, 8, "sankeyString"),
            (6, 3, "sankeyKeyword"),
            (6, 25, "sankeyString"),
            (7, 3, "sankeyAttribute"),
            (7, 11, "sankeyNumber"),
            (8, 11, "sankeyConstant"),
            (9, 9, "sankeyKeyword"),
            (12, 8, "sankeyOperator"),
            (12, 22, "sankeyOperator"),
            (12, 24, "sankeyNumber"),
            (13, 23, "sankeyNumber"),
            (14, 18, "sankeyNumber"),
            (15, 29, "sankeyAttribute"),
            (15, 43, "sankeyNumber"),
            (15, 56, "sankeyString"),
            (16, 1, "sankeyDelimiter"),
        ],
    },
    TypeSpec {
        ft: "sunburst",
        extensions: &["sbrst", "sunburst"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Operator",
            "Delimiter",
            "Number",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "sunburstComment"),
            (2, 1, "sunburstComment"),
            (3, 1, "sunburstComment"),
            (5, 1, "sunburstKeyword"),
            (5, 10, "sunburstString"),
            (6, 3, "sunburstKeyword"),
            (6, 26, "sunburstString"),
            (7, 3, "sunburstAttribute"),
            (7, 11, "sunburstNumber"),
            (8, 3, "sunburstKeyword"),
            (9, 10, "sunburstOperator"),
            (9, 12, "sunburstNumber"),
            (9, 18, "sunburstKeyword"),
            (9, 35, "sunburstAttribute"),
            (9, 49, "sunburstNumber"),
            (11, 16, "sunburstNumber"),
            (14, 25, "sunburstConstant"),
            (15, 1, "sunburstDelimiter"),
        ],
    },
    TypeSpec {
        ft: "manifest",
        extensions: &["mfst"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Operator",
            "Delimiter",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "manifestComment"),
            (2, 1, "manifestComment"),
            (3, 1, "manifestComment"),
            (5, 1, "manifestKeyword"),
            (5, 10, "manifestString"),
            (6, 3, "manifestAttribute"),
            (6, 11, "manifestString"),
            (7, 10, "manifestConstant"),
            (8, 3, "manifestKeyword"),
            (8, 23, "manifestString"),
            (9, 3, "manifestKeyword"),
            (10, 5, "manifestKeyword"),
            (11, 18, "manifestAttribute"),
            (11, 36, "manifestKeyword"),
            (12, 33, "manifestKeyword"),
            (13, 7, "manifestKeyword"),
            (13, 20, "manifestAttribute"),
            (13, 27, "manifestString"),
            (17, 3, "manifestKeyword"),
            (17, 22, "manifestKeyword"),
            (17, 29, "manifestOperator"),
            (19, 1, "manifestDelimiter"),
        ],
    },
    TypeSpec {
        ft: "gantt",
        extensions: &["gantt"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Operator",
            "Date",
            "Delimiter",
            "Number",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "ganttComment"),
            (2, 1, "ganttComment"),
            (3, 1, "ganttComment"),
            (5, 1, "ganttKeyword"),
            (5, 7, "ganttString"),
            (6, 3, "ganttAttribute"),
            (6, 14, "ganttConstant"),
            (7, 3, "ganttAttribute"),
            (7, 11, "ganttDate"),
            (8, 3, "ganttKeyword"),
            (8, 22, "ganttString"),
            (9, 3, "ganttKeyword"),
            (10, 5, "ganttKeyword"),
            (10, 37, "ganttKeyword"),
            (10, 40, "ganttNumber"),
            (10, 42, "ganttKeyword"),
            (10, 46, "ganttNumber"),
            (11, 30, "ganttKeyword"),
            (11, 46, "ganttNumber"),
            (14, 38, "ganttKeyword"),
            (14, 48, "ganttNumber"),
            (15, 5, "ganttKeyword"),
            (17, 36, "ganttDate"),
            (17, 51, "ganttNumber"),
            (18, 9, "ganttOperator"),
            (18, 16, "ganttAttribute"),
            (19, 1, "ganttDelimiter"),
        ],
    },
    TypeSpec {
        ft: "timing",
        extensions: &["timing"],
        groups: &[
            "Keyword",
            "Attribute",
            "Constant",
            "Level",
            "Delimiter",
            "Number",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "timingComment"),
            (2, 1, "timingComment"),
            (3, 1, "timingComment"),
            (5, 1, "timingKeyword"),
            (5, 8, "timingString"),
            (6, 3, "timingAttribute"),
            (7, 3, "timingKeyword"),
            (7, 26, "timingString"),
            (8, 3, "timingKeyword"),
            (8, 20, "timingKeyword"),
            (8, 25, "timingNumber"),
            (8, 27, "timingKeyword"),
            (9, 3, "timingKeyword"),
            (9, 19, "timingKeyword"),
            (9, 22, "timingNumber"),
            (10, 3, "timingKeyword"),
            (10, 23, "timingAttribute"),
            (10, 32, "timingNumber"),
            (11, 3, "timingKeyword"),
            (12, 5, "timingNumber"),
            (12, 7, "timingKeyword"),
            (17, 5, "timingLevel"),
            (19, 5, "timingLevel"),
            (21, 44, "timingAttribute"),
            (21, 54, "timingNumber"),
            (22, 5, "timingString"),
            (25, 1, "timingDelimiter"),
        ],
    },
    TypeSpec {
        ft: "state",
        extensions: &["sm", "state"],
        groups: &[
            "Keyword",
            "Attribute",
            "Operator",
            "Number",
            "Delimiter",
            "String",
            "Escape",
            "Comment",
        ],
        cases: &[
            (1, 1, "stateComment"),
            (2, 1, "stateComment"),
            (3, 1, "stateComment"),
            (5, 1, "stateKeyword"),
            (5, 7, "stateString"),
            (6, 3, "stateAttribute"),
            (7, 3, "stateKeyword"),
            (7, 23, "stateString"),
            (8, 3, "stateKeyword"),
            (8, 14, "stateString"),
            (8, 34, "stateAttribute"),
            (9, 34, "stateAttribute"),
            (9, 44, "stateNumber"),
            (10, 41, "stateAttribute"),
            (11, 3, "stateKeyword"),
            (12, 8, "stateOperator"),
            (12, 17, "stateString"),
            (15, 1, "stateDelimiter"),
        ],
    },
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn editor_dir() -> PathBuf {
    root().join("editors/nvim")
}

fn nvim() -> Option<&'static str> {
    let output = Command::new("nvim").arg("--version").output().ok()?;
    output.status.success().then_some("nvim")
}

/// The filetype an extension maps to, across all diagram types.
fn filetype_for_extension(extension: &str) -> Option<&'static str> {
    TYPES
        .iter()
        .find(|spec| spec.extensions.contains(&extension))
        .map(|spec| spec.ft)
}

fn collect_examples(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_examples(&path, out);
        } else if let Some(ext) = path.extension().and_then(|ext| ext.to_str())
            && filetype_for_extension(ext).is_some()
        {
            out.push(path);
        }
    }
}

fn nvim_args() -> Vec<String> {
    vec![
        "--headless".to_string(),
        "--clean".to_string(),
        "--cmd".to_string(),
        format!("set runtimepath^={}", editor_dir().display()),
        "--cmd".to_string(),
        "filetype on".to_string(),
        "--cmd".to_string(),
        "set shortmess+=F".to_string(),
    ]
}

fn run_nvim(args: Vec<String>) -> std::process::Output {
    Command::new(nvim().expect("checked by caller"))
        .args(args)
        .current_dir(root())
        .output()
        .expect("run nvim")
}

fn output_text(output: &std::process::Output) -> String {
    format!(
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn editor_files_are_present_and_wired_up() {
    let editor = editor_dir();
    for file in [
        "lua/swimflow/init.lua",
        "README.rst",
        "ftdetect/actdiag.vim",
        "syntax/actdiag.vim",
        "ftplugin/actdiag.vim",
    ] {
        assert!(editor.join(file).is_file(), "missing editors/nvim/{file}");
    }

    for spec in TYPES {
        let ft = spec.ft;

        let ftdetect = std::fs::read_to_string(editor.join(format!("ftdetect/{ft}.vim"))).unwrap();
        for extension in spec.extensions {
            assert!(
                ftdetect.contains(&format!("*.{extension}")),
                "ftdetect/{ft}.vim does not map *.{extension}"
            );
        }
        assert!(
            ftdetect.contains(&format!("setfiletype {ft}")),
            "ftdetect/{ft}.vim does not set the {ft} filetype"
        );

        let syntax = std::fs::read_to_string(editor.join(format!("syntax/{ft}.vim"))).unwrap();
        for group in spec.groups {
            assert!(
                syntax.contains(&format!("{ft}{group}")),
                "syntax/{ft}.vim does not define {ft}{group}"
            );
        }
        assert!(
            syntax.contains(&format!("b:current_syntax = \"{ft}\"")),
            "syntax/{ft}.vim does not set b:current_syntax"
        );

        let ftplugin = std::fs::read_to_string(editor.join(format!("ftplugin/{ft}.vim"))).unwrap();
        assert!(ftplugin.contains("commentstring=//%s"));
        assert!(ftplugin.contains("b:undo_ftplugin"));
        for extension in spec.extensions {
            assert!(
                ftplugin.contains(&format!(".{extension}")),
                "ftplugin/{ft}.vim does not add .{extension} to suffixesadd"
            );
        }
    }

    let lua = std::fs::read_to_string(editor.join("lua/swimflow/init.lua")).unwrap();
    for spec in TYPES {
        for extension in spec.extensions {
            // The leading space keeps `diag = "actdiag"` from matching inside
            // `actdiag = "actdiag"`.
            assert!(
                lua.contains(&format!(" {extension} = \"{}\"", spec.ft)),
                "lua/swimflow/init.lua does not map {extension} to {}",
                spec.ft
            );
        }
    }
}

#[test]
fn every_example_gets_its_filetype() {
    let Some(nvim) = nvim() else {
        eprintln!("nvim not installed; skipping headless filetype checks");
        return;
    };

    let mut examples = Vec::new();
    collect_examples(&root().join("examples"), &mut examples);
    assert!(!examples.is_empty());

    for path in examples {
        let relative = path.strip_prefix(root()).unwrap().to_string_lossy();
        let extension = path.extension().and_then(|ext| ext.to_str()).unwrap();
        let expected = filetype_for_extension(extension).unwrap();
        let lua = r#"lua print("FT="..vim.bo.filetype.." CS="..vim.bo.commentstring)"#;
        let mut args = nvim_args();
        args.push(format!("+edit {relative}"));
        args.push(format!("+{lua}"));
        args.push("+qa!".to_string());

        let output = run_nvim(args);
        let text = output_text(&output);
        assert!(
            output.status.success(),
            "{nvim} failed for {relative}\n{text}"
        );
        assert!(
            text.contains(&format!("FT={expected} CS=//%s")),
            "wrong filetype/commentstring for {relative} (want {expected})\n{text}"
        );
    }
}

#[test]
fn representative_syntax_groups_are_applied() {
    let Some(nvim) = nvim() else {
        eprintln!("nvim not installed; skipping syntax group checks");
        return;
    };

    for spec in TYPES {
        // (line, column, expected group) in the type's fixture.
        let table = spec
            .cases
            .iter()
            .map(|(line, column, group)| format!("{{{line},{column},\"{group}\"}}"))
            .collect::<Vec<_>>()
            .join(",");
        let lua = format!(
            r#"lua local cases={{{table}}}; local ok=true; for _,x in ipairs(cases) do local n=vim.fn.synIDattr(vim.fn.synID(x[1],x[2],1),"name"); if n~=x[3] then print("MISMATCH "..x[1]..":"..x[2].." got="..n.." want="..x[3]); ok=false end end; print(ok and "SYNTAX_OK" or "SYNTAX_FAIL")"#
        );

        let fixture = format!("tests/fixtures/syntax_highlight.{}", spec.extensions[0]);
        let mut args = nvim_args();
        args.push(format!("+edit {fixture}"));
        args.push(format!("+{lua}"));
        args.push("+if v:errmsg != '' | cquit 1 | endif".to_string());
        args.push("+qa!".to_string());

        let output = run_nvim(args);
        let text = output_text(&output);
        assert!(
            output.status.success(),
            "{nvim} reported an error for {fixture}\n{text}"
        );
        assert!(
            text.contains("SYNTAX_OK"),
            "syntax group check failed for {fixture}\n{text}"
        );
        assert!(
            !text.contains("MISMATCH"),
            "syntax group check failed for {fixture}\n{text}"
        );
    }
}
