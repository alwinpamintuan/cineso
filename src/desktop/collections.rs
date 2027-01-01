//! Keep the editor's draft and preview separate from the saved, live catalog.
use super::{App, Msg, post};
use anyhow::{Result, ensure};
use cineso::{
    config::{self, Row},
    library::collections,
    media::artwork,
};
use rfd::FileDialog;
use serde_json::{Value, json};

impl App {
    pub(super) fn collection_request(&self, msg: &Value) {
        let value = msg["value"].clone();
        let op = msg["action"].as_str().unwrap_or("").to_string();
        let proxy = self.proxy.clone();
        let serial = self.serial;
        let art = artwork::directory(&self.root);
        let lib = self.data.read().unwrap().clone();
        std::thread::spawn(move || {
            let task = || -> Result<Value> {
                let dialog = || FileDialog::new().add_filter("Cineso collection", &["json"]);
                match op.as_str() {
                    "collectionPreview" => {
                        let row: Row = serde_json::from_value(value["row"].clone())?;
                        row.validate_collection()?;
                        let ids: Vec<_> = collections::preview(&row, &lib)
                            .iter()
                            .map(|m| &m.id)
                            .collect();
                        return Ok(json!({"ids":ids}));
                    }
                    "collectionImage" => {
                        if let Some(file) = FileDialog::new()
                            .set_title("Collection artwork")
                            .add_filter("JPEG or PNG", &["jpg", "jpeg", "png"])
                            .pick_file()
                        {
                            ensure!(
                                file.metadata()?.len() <= 8 * 1024 * 1024,
                                "Choose artwork up to 8 MB."
                            );
                            return Ok(json!({"art":artwork::custom(&art,&std::fs::read(file)?)?}));
                        }
                    }
                    "collectionImport" => {
                        if let Some(file) = dialog().pick_file() {
                            let (row, scope) = config::collections::import(&file)?;
                            return Ok(json!({"imported":row,"scope":scope}));
                        }
                    }
                    "collectionExport" => {
                        let row: Row = serde_json::from_value(value["row"].clone())?;
                        if let Some(file) = dialog()
                            .set_file_name("Personal collection.json")
                            .save_file()
                        {
                            config::collections::export(&row, &file)?;
                            return Ok(
                                json!({"notice":"Collection exported without links, paths or artwork."}),
                            );
                        }
                    }
                    _ => {}
                }
                Ok(Value::Null)
            };
            let payload = task().unwrap_or_else(|e| json!({"error":e.to_string()}));
            post(
                &proxy,
                Msg::Collection(
                    serial,
                    json!({"request":value["request"],"op":op,"data":payload}),
                ),
            );
        });
    }
}
