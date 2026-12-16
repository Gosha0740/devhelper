use std::env;
use std::path::PathBuf;

use crate::scan::{Folder, Group};

const LOCAL: [(Group, &str); 9] = [
    (Group::Node, "npm-cache"),
    (Group::Node, r"Yarn\Cache"),
    (Group::Node, r"pnpm\store"),
    (Group::Node, "deno"),
    (Group::Python, r"pip\Cache"),
    (Group::Python, r"uv\cache"),
    (Group::Python, r"pypoetry\Cache"),
    (Group::Go, "go-build"),
    (Group::Php, "Composer"),
];

const PROFILE: [(Group, &str); 5] = [
    (Group::Node, r".bun\install\cache"),
    (Group::Rust, r".cargo\registry"),
    (Group::Go, r"go\pkg\mod"),
    (Group::Java, r".gradle\caches"),
    (Group::DotNet, r".nuget\packages"),
];

const UNSURE: [(Group, &str, &str); 2] = [
    (
        Group::Rust,
        r".cargo\git",
        "may hold code that is gone from its server",
    ),
    (
        Group::Java,
        r".m2\repository",
        "may hold builds that cannot be downloaded",
    ),
];

pub fn installed() -> Vec<Folder> {
    let local = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let profile = env::var_os("USERPROFILE").map(PathBuf::from);

    let local = local.iter().flat_map(|base| {
        LOCAL
            .iter()
            .map(|(group, path)| Folder::new(base.join(path), *group))
    });
    let user = profile.iter().flat_map(|base| {
        PROFILE
            .iter()
            .map(|(group, path)| Folder::new(base.join(path), *group))
    });
    let unsure = profile.iter().flat_map(|base| {
        UNSURE.iter().map(|(group, path, warning)| Folder {
            warning: Some(warning),
            ..Folder::new(base.join(path), *group)
        })
    });

    local
        .chain(user)
        .chain(unsure)
        .filter(|cache| cache.path.is_dir())
        .collect()
}
