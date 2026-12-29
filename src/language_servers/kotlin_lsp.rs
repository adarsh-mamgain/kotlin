use std::fs;

use zed_extension_api::{self as zed, make_file_executable, Result};

use crate::language_servers::util;

pub struct KotlinLSP {
    cached_binary_path: Option<String>,
}

impl KotlinLSP {
    pub const LANGUAGE_SERVER_ID: &'static str = "kotlin-lsp";

    pub fn new() -> Self {
        KotlinLSP {
            cached_binary_path: None,
        }
    }

    pub fn language_server_binary_path(
        &mut self,
        language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<String> {
        if let Some(path) = worktree
            .which("kotlin-lsp")
            .or_else(|| self.cached_binary_path.clone())
        {
            return Ok(path);
        }

        zed::set_language_server_installation_status(
            language_server_id,
            &zed::LanguageServerInstallationStatus::CheckingForUpdate,
        );
        let release = match zed::latest_github_release(
            "Kotlin/kotlin-lsp",
            zed::GithubReleaseOptions {
                require_assets: false,
                pre_release: false,
            },
        ) {
            Ok(release) => release,
            // Offline or rate limited: start the newest version we already have instead of failing.
            Err(error) => {
                let binary_path = newest_installed_binary().ok_or(error)?;
                self.cached_binary_path = Some(binary_path.clone());
                return Ok(binary_path);
            }
        };

        zed::set_language_server_installation_status(
            language_server_id,
            &zed::LanguageServerInstallationStatus::Downloading,
        );

        let binary_path = download_from_teamcity(
            release
                .version
                .strip_prefix("kotlin-lsp/v")
                .unwrap_or(&release.version),
        )?;

        self.cached_binary_path = Some(binary_path.clone());
        Ok(binary_path)
    }
}

/// The binary of the newest `kotlin-lsp-<version>` directory that is fully installed.
fn newest_installed_binary() -> Option<String> {
    let prefix = format!("{}-", KotlinLSP::LANGUAGE_SERVER_ID);
    fs::read_dir(".")
        .ok()?
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            let version = name.strip_prefix(&prefix)?.to_string();
            let parts = version
                .split('.')
                .map(|part| part.parse::<u64>().ok())
                .collect::<Option<Vec<_>>>()?;
            let binary_path = binary_path(&version);
            fs::metadata(&binary_path)
                .is_ok_and(|metadata| metadata.is_file())
                .then_some((parts, binary_path))
        })
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, binary_path)| binary_path)
}

fn extension_dir(version: &str) -> String {
    format!(
        "{server_id}-{version}",
        server_id = KotlinLSP::LANGUAGE_SERVER_ID
    )
}

fn binary_path(version: &str) -> String {
    let (os, _) = zed_extension_api::current_platform();
    let extension_dir = extension_dir(version);
    let target_dir = match os {
        zed::Os::Windows => extension_dir,
        _ => format!("{extension_dir}/kotlin-server-{version}"),
    };
    format!(
        "{target_dir}/bin/intellij-server{exe_suffix}",
        exe_suffix = match os {
            zed::Os::Windows => ".exe",
            _ => "",
        }
    )
}

fn download_from_teamcity(version: &str) -> Result<String> {
    let (os, arch) = zed_extension_api::current_platform();

    // WIN https://download.jetbrains.com/language-server/kotlin-server/262.9593.0/kotlin-server-262.9593.0.win.zip
    // WIN ARM https://download.jetbrains.com/language-server/kotlin-server/262.9593.0/kotlin-server-262.9593.0-aarch64.win.zip
    // LINUX https://download.jetbrains.com/language-server/kotlin-server/262.9593.0/kotlin-server-262.9593.0.tar.gz
    // LINUX ARM https://download.jetbrains.com/language-server/kotlin-server/262.9593.0/kotlin-server-262.9593.0-aarch64.tar.gz
    // MAC https://download.jetbrains.com/language-server/kotlin-server/262.9593.0/kotlin-server-262.9593.0.sit
    // MAC ARM https://download.jetbrains.com/language-server/kotlin-server/262.9593.0/kotlin-server-262.9593.0-aarch64.sit

    let arch_suffix = match arch {
        zed::Architecture::X8664 => "",
        zed::Architecture::Aarch64 => "-aarch64",
        _ => {
            return Err("Platform X86 is not supported by the Kotlin language server.".to_string())
        }
    };

    let asset_name = match os {
        zed::Os::Windows => format!("kotlin-server-{version}{arch_suffix}.win.zip"),
        zed::Os::Mac => format!("kotlin-server-{version}{arch_suffix}.sit"),
        zed::Os::Linux => format!("kotlin-server-{version}{arch_suffix}.tar.gz"),
    };

    let url = format!(
        "https://download.jetbrains.com/language-server/kotlin-server/{version}/{asset_name}"
    );

    let extension_dir = extension_dir(version);
    let binary_path = binary_path(version);

    if !fs::metadata(&extension_dir).is_ok_and(|metadata| metadata.is_dir()) {
        let downloaded_file_type = match os {
            // We don't ask questions as to why `sit` == `zip`. Let JetBrains keep their secrets there
            zed::Os::Windows | zed::Os::Mac => zed_extension_api::DownloadedFileType::Zip,
            zed::Os::Linux => zed_extension_api::DownloadedFileType::GzipTar,
        };

        zed::download_file(&url, &extension_dir, downloaded_file_type)?;
        make_file_executable(&binary_path)?;
        util::remove_outdated_versions(KotlinLSP::LANGUAGE_SERVER_ID, &extension_dir)?;
    }

    Ok(binary_path)
}
