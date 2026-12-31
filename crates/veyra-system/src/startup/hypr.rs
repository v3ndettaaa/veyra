//! Static startup inventory. Only visit explicit includes and launch statements.
//! A syntax tree keeps strings, comments, keybinds and other callbacks out of the list.
use super::{Inventory, Item, Source, command_args, command_name, text};
use crate::hyprland::Provider;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use tree_sitter::{Node, Parser};

type Vars = BTreeMap<String, String>;
const MAX_COMMAND: usize = 4096;
const MAX_ENTRIES: usize = 1024;

pub(super) fn inspect(file: &Path, kind: Provider, config: &Path, inv: &mut Inventory) -> bool {
    let mut reader = Reader {
        inv,
        root: file.parent().unwrap_or(Path::new(".")),
        seen: BTreeSet::new(),
        vars: Vars::new(),
        remaining: 8 * 1024 * 1024,
        partial: false,
        runner: false,
    };
    if kind == Provider::Hyprlang {
        reader
            .vars
            .insert("$XDG_CONFIG_HOME".into(), config.display().to_string());
        if let Some(home) = dirs::home_dir() {
            reader
                .vars
                .insert("$HOME".into(), home.display().to_string());
        }
    }
    reader.visit(file, kind);
    if reader.inv.files.is_empty() {
        reader.inv.warnings.push(format!(
            "Could not read {}. Check your Hyprland config path.",
            file.display()
        ));
    } else if reader.partial {
        reader.inv.warnings.push("Some includes or commands could not be read statically. Check your config before adding an app.".into());
    }
    reader.runner
}

struct Reader<'a> {
    inv: &'a mut Inventory,
    root: &'a Path,
    seen: BTreeSet<PathBuf>,
    vars: Vars,
    remaining: usize,
    partial: bool,
    runner: bool,
}

impl Reader<'_> {
    fn visit(&mut self, file: &Path, kind: Provider) {
        if self.seen.len() >= 64 || self.inv.entries.len() >= MAX_ENTRIES || self.remaining == 0 {
            self.partial = true;
            return;
        }
        let Ok(real) = file.canonicalize() else {
            self.partial = true;
            return;
        };
        if !self.seen.insert(real.clone()) {
            return;
        }
        let Some(data) = text(&real).filter(|s| s.len() <= self.remaining) else {
            self.partial = true;
            return;
        };
        self.remaining -= data.len();
        self.inv.files.push(file.to_owned());
        if real != file {
            self.inv
                .profiles
                .push(format!("Linked config → {}", real.display()));
        }
        match kind {
            Provider::Hyprlang => self.conf(file, &data),
            Provider::Lua => {
                let mut parser = Parser::new();
                if parser
                    .set_language(&tree_sitter_lua::LANGUAGE.into())
                    .is_ok()
                    && let Some(tree) = parser.parse(&data, None)
                {
                    self.partial |= tree.root_node().has_error();
                    self.lua_block(file, &data, tree.root_node(), &mut Vars::new(), false);
                } else {
                    self.partial = true;
                }
            }
        }
    }

    fn conf(&mut self, file: &Path, data: &str) {
        for raw in data.lines() {
            let Some((key, value)) = raw.trim().split_once('=') else {
                continue;
            };
            let key = key.trim();
            if !(key.starts_with('$') || matches!(key, "source" | "exec" | "exec-once")) {
                continue;
            }
            let mut value = value.split('#').next().unwrap_or("").trim().to_string();
            for (k, v) in self.vars.iter().rev() {
                if value.len() > MAX_COMMAND {
                    break;
                }
                if value.contains(k) {
                    value = value.replace(k, v);
                }
            }
            if value.len() > MAX_COMMAND || value.is_empty() {
                self.partial = true;
                continue;
            }
            if key.starts_with('$') {
                if self.vars.len() < 128
                    && key.len() > 1
                    && !matches!(key, "$HOME" | "$XDG_CONFIG_HOME")
                {
                    self.vars.insert(key.into(), value);
                }
            } else if key == "source" {
                let value = value.trim_matches(['"', '\'']);
                let path = match value.strip_prefix("~/").zip(dirs::home_dir()) {
                    Some((tail, home)) => home.join(tail),
                    None => file.parent().unwrap_or(self.root).join(value),
                };
                if path.is_file() {
                    self.visit(&path, Provider::Hyprlang);
                } else if !path.to_string_lossy().contains("**")
                    && let Ok(paths) = glob::glob(&path.to_string_lossy())
                {
                    let mut found = false;
                    for child in paths.take(64).flatten() {
                        found = true;
                        self.visit(&child, Provider::Hyprlang);
                    }
                    self.partial |= !found;
                } else {
                    self.partial = true;
                }
            } else {
                let cmd = value
                    .strip_prefix('[')
                    .and_then(|v| v.split_once(']'))
                    .map(|(_, r)| r)
                    .unwrap_or(&value);
                self.launch(file, key, cmd);
            }
        }
    }

    fn include(&mut self, name: &str, module: bool) {
        let mut path = self.root.join(name);
        if module && !name.ends_with(".lua") {
            let stem = if name.contains('/') {
                name.to_owned()
            } else {
                name.replace('.', "/")
            };
            path = self.root.join(format!("{stem}.lua"));
            if !path.is_file() {
                path = self.root.join(stem).join("init.lua");
            }
        }
        self.visit(&path, Provider::Lua);
    }

    fn lua_block(
        &mut self,
        file: &Path,
        data: &str,
        block: Node<'_>,
        locals: &mut Vars,
        startup: bool,
    ) {
        for node in block.named_children(&mut block.walk()) {
            if node.has_error() {
                continue;
            }
            let local = node.kind() == "variable_declaration";
            let stmt = if local {
                node.named_child(0).unwrap_or(node)
            } else {
                node
            };
            let mut call = stmt;
            if stmt.kind() == "assignment_statement" {
                let Some(name) = stmt.named_child(0).and_then(|v| v.named_child(0)) else {
                    continue;
                };
                if name.kind() != "identifier" {
                    continue;
                }
                let name = &data[name.byte_range()];
                let Some(expr) = stmt.named_child(1).and_then(|v| v.named_child(0)) else {
                    continue;
                };
                let value = literal(expr, data, locals, &self.vars, 0);
                let scope = if local || locals.contains_key(name) {
                    &mut *locals
                } else {
                    &mut self.vars
                };
                if scope.len() < 128 {
                    scope.insert(name.into(), value.unwrap_or_default());
                }
                call = expr;
            }
            if call.kind() != "function_call" {
                continue;
            }
            let Some(func) = call.child_by_field_name("name") else {
                continue;
            };
            let name = &data[func.byte_range()];
            let Some(args) = call.child_by_field_name("arguments") else {
                continue;
            };
            let mut cursor = args.walk();
            let mut args = args
                .named_children(&mut cursor)
                .filter(|v| v.kind() != "comment");
            let Some(first) = args.next() else { continue };
            if !matches!(name, "require" | "dofile" | "hl.on" | "hl.exec_cmd") {
                continue;
            }
            let value = literal(first, data, locals, &self.vars, 0).filter(|s| !s.is_empty());
            match name {
                "require" | "dofile" => {
                    if let Some(path) = value {
                        self.include(&path, name == "require");
                    } else {
                        self.partial = true;
                    }
                }
                "hl.on" if !startup && value.as_deref() == Some("hyprland.start") => {
                    if let Some(handler) = args.next().filter(|n| n.kind() == "function_definition")
                    {
                        if let Some(body) = handler.child_by_field_name("body") {
                            self.lua_block(file, data, body, &mut locals.clone(), true);
                        }
                    } else {
                        self.partial = true;
                    }
                }
                "hl.exec_cmd" => {
                    if let Some(cmd) = value {
                        self.launch(
                            file,
                            if startup {
                                "hyprland.start"
                            } else {
                                "hl.exec_cmd"
                            },
                            &cmd,
                        );
                    } else {
                        self.partial = true;
                    }
                }
                _ => {}
            }
        }
    }

    fn launch(&mut self, file: &Path, key: &str, cmd: &str) {
        let Ok(words) = shell_words::split(cmd) else {
            self.partial = true;
            return;
        };
        for group in words.split(|s| matches!(s.as_str(), "&" | "&&" | ";" | "||")) {
            if self.inv.entries.len() >= MAX_ENTRIES {
                self.partial = true;
                break;
            }
            let args = command_args(group);
            let name = command_name(args);
            if name.is_empty() {
                continue;
            }
            self.runner |= name == "dex"
                && args
                    .iter()
                    .any(|a| matches!(a.as_str(), "-a" | "--autostart"));
            let args: Vec<_> = args.iter().map(String::as_str).collect();
            let label = veyra_core::distro::shell_name(&args)
                .map(|shell| format!("{shell}  ·  {name}"))
                .unwrap_or_else(|| name.clone());
            self.inv.entries.push(Item {
                name: label,
                command: name,
                enabled: true,
                source: Source::Hyprland,
                detail: format!(
                    "{key}  ·  {}  ·  Read only",
                    file.file_name().unwrap_or_default().to_string_lossy()
                ),
                path: file.into(),
                protected: true,
                id: String::new(),
                hash: String::new(),
            });
        }
    }
}

// Resolve only literal strings, simple variable references and concatenation.
// Never invoke Lua, shell expansion or environment lookups from a dotfile.
fn literal(
    node: Node<'_>,
    data: &str,
    locals: &Vars,
    globals: &Vars,
    depth: usize,
) -> Option<String> {
    if depth > 16 || node.byte_range().len() > MAX_COMMAND {
        return None;
    }
    let text = &data[node.byte_range()];
    match node.kind() {
        "string" => {
            let content = &data[node.child_by_field_name("content")?.byte_range()];
            if text.starts_with('[') {
                return Some(content.into());
            }
            let mut chars = content.chars();
            let mut out = String::new();
            while let Some(c) = chars.next() {
                out.push(if c == '\\' {
                    match chars.next()? {
                        c @ ('\\' | '"' | '\'') => c,
                        't' => '\t',
                        'n' => '\n',
                        _ => return None,
                    }
                } else {
                    c
                });
            }
            Some(out)
        }
        "identifier" => locals.get(text).or_else(|| globals.get(text)).cloned(),
        "binary_expression"
            if &data[node.child_by_field_name("operator")?.byte_range()] == ".." =>
        {
            let part = |key| {
                literal(
                    node.child_by_field_name(key)?,
                    data,
                    locals,
                    globals,
                    depth + 1,
                )
            };
            let value = part("left")? + &part("right")?;
            (value.len() <= MAX_COMMAND).then_some(value)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn serpantinum_modules_exclude_shortcuts_shutdown_and_comments() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::create_dir(dir.join("config")).unwrap();
        let root = dir.join("hyprland.lua");
        fs::write(
            &root,
            r#"
            require("config/variables")
            require "config.autostart"
            require("config/keybinds")
            -- require("old")
            --[[ hl.exec_cmd("comment") ]]
            local example = 'hl.exec_cmd("example")'
            hl.on("hyprland.shutdown", function() hl.exec_cmd("shutdown") end)
        "#,
        )
        .unwrap();
        fs::write(dir.join("config/variables.lua"), r#"terminal = "kitty""#).unwrap();
        fs::write(
            dir.join("config/autostart.lua"),
            r#"
            require("hyprland")
            hl.on("hyprland.start", function()
                hl.exec_cmd("serpantinumd start")
                hl.exec_cmd('/usr/lib/hyprpolkitagent/hyprpolkitagent')
                hl.exec_cmd(terminal .. " -e htop")
                hl.exec_cmd([[waybar & hyprpaper & firefox]])
            end)
        "#,
        )
        .unwrap();
        fs::write(
            dir.join("config/keybinds.lua"),
            r#"
            hl.bind("SUPER + L", hl.dsp.exec_cmd("serpantinum lock"))
            hl.bind("SUPER + R", function() hl.exec_cmd("reload") end)
        "#,
        )
        .unwrap();
        let mut inv = Inventory::default();
        assert!(!inspect(&root, Provider::Lua, dir, &mut inv));
        assert_eq!(inv.files.len(), 4);
        assert!(inv.warnings.is_empty());
        assert_eq!(
            inv.entries
                .iter()
                .map(|v| v.name.as_str())
                .collect::<Vec<_>>(),
            [
                "Serpantinum  ·  serpantinumd",
                "hyprpolkitagent",
                "kitty",
                "Waybar  ·  waybar",
                "hyprpaper",
                "firefox"
            ]
        );
        assert!(inv.entries.iter().all(|v| v.protected
            && v.source == Source::Hyprland
            && v.path.ends_with("config/autostart.lua")));
    }

    #[test]
    fn linked_lua_is_bounded_and_never_runs_dynamic_code() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let root = dir.join("hyprland.lua");
        fs::write(
            &root,
            format!(
                r#"
            os.execute("touch {}/unexpected")
            dofile("login.lua")
            require("alias")
            require(dynamic())
            hl.exec_cmd(get_command())
        "#,
                dir.display()
            ),
        )
        .unwrap();
        fs::write(
            dir.join("login.lua"),
            r#"
            local app = "env FOO=bar uwsm app -- qs -c noctalia-shell"
            hl.on('hyprland.start', function()
                hl.exec_cmd(app)
                hl.exec_cmd("dex --autostart --environment Hyprland")
            end)
        "#,
        )
        .unwrap();
        std::os::unix::fs::symlink("login.lua", dir.join("alias.lua")).unwrap();
        let mut inv = Inventory::default();
        assert!(inspect(&root, Provider::Lua, dir, &mut inv));
        assert_eq!(inv.entries.len(), 2);
        assert_eq!(inv.entries[0].name, "Noctalia  ·  qs");
        assert_eq!(inv.warnings.len(), 1);
        assert!(!dir.join("unexpected").exists());
    }
}
