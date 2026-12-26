//! 工作台和生活页上的应用的名单。它们的快捷方式放在哪里，见 `shelves`。
use crate::db::{err, Db, Result};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct App {
    pub id: i64,
    pub name: String,
    /// 在哪个分组，空的是工作台
    #[serde(skip)]
    pub group: Option<i64>,
    /// Windows 应用列表里的编号；为空时靠快捷方式打开
    #[serde(skip)]
    pub listed: Option<String>,
    /// 0.16 以前存的那份，名字是一串数字。放进分组的文件夹后就空了
    #[serde(skip)]
    pub link: Option<String>,
    /// 在分组文件夹里的文件名
    #[serde(skip)]
    pub file: Option<String>,
    /// 从应用列表里加的，当时指着哪个程序
    #[serde(skip)]
    pub target: Option<String>,
}

/// 一个应用是从哪里加的
pub enum From<'a> {
    /// Windows 应用列表：编号，和它指着的程序
    List(&'a str, Option<&'a str>),
    /// 分组文件夹里的快捷方式
    File(&'a str),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub apps: Vec<App>,
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<App> {
    Ok(App { id: r.get(0)?, name: r.get(1)?, listed: r.get(2)?, link: r.get(3)?, target: r.get(4)?, file: r.get(5)?, group: r.get(6)? })
}

impl Db {
    /// `group` 为空时是工作台上的。
    pub fn apps(&self, group: Option<i64>) -> Result<Vec<App>> {
        let mut st = self.0.prepare("SELECT id, name, listed, link, target, file, app_group FROM app WHERE app_group IS ?1 ORDER BY id").map_err(err)?;
        let all = st.query_map([group], row).map_err(err)?;
        all.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn app(&self, id: i64) -> Result<App> {
        let found = self.0.query_row("SELECT id, name, listed, link, target, file, app_group FROM app WHERE id = ?1", [id], row).optional().map_err(err)?;
        found.ok_or("它已经从面板移除了".into())
    }

    pub fn app_groups(&self) -> Result<Vec<Group>> {
        let mut st = self.0.prepare("SELECT id, name FROM app_group ORDER BY id").map_err(err)?;
        let all = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?.collect::<rusqlite::Result<Vec<(i64, String)>>>();
        all.map_err(err)?.into_iter().map(|(id, name)| Ok(Group { id, name, apps: self.apps(Some(id))? })).collect()
    }

    /// 同一处已经有同名的，不重复添加，返回假。
    pub fn add_app(&self, group: Option<i64>, name: &str, from: From) -> Result<bool> {
        if self.has_app(group, name)? {
            return Ok(false);
        }
        let (listed, target, file) = match from {
            From::List(id, target) => (Some(id), target, None),
            From::File(file) => (None, None, Some(file)),
        };
        self.0
            .execute("INSERT INTO app (app_group, name, listed, target, file) VALUES (?1, ?2, ?3, ?4, ?5)", params![group, name, listed, target, file])
            .map_err(err)?;
        Ok(true)
    }

    pub fn has_app(&self, group: Option<i64>, name: &str) -> Result<bool> {
        Ok(self.apps(group)?.iter().any(|a| a.name.to_lowercase() == name.to_lowercase()))
    }

    pub(crate) fn forget_app(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM app WHERE id = ?1", [id]).map_err(err)?;
        Ok(())
    }

    /// 这个名字能不能用。`id` 是正在改名的那个。
    pub(crate) fn check_group(&self, id: Option<i64>, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err("请写分组的名字".into());
        }
        if self.app_groups()?.iter().any(|g| g.name == name && Some(g.id) != id) {
            return Err(format!("已经有一个叫「{name}」的分组"));
        }
        Ok(())
    }

    /// 连同里面的应用一起划掉。
    pub(crate) fn forget_group(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM app WHERE app_group = ?1", [id]).map_err(err)?;
        self.0.execute("DELETE FROM app_group WHERE id = ?1", [id]).map_err(err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_work_apps_and_groups_apart() {
        let db = Db::memory().unwrap();
        let names = |db: &Db| db.app_groups().unwrap().into_iter().map(|g| g.name).collect::<Vec<_>>();
        assert_eq!(names(&db), ["社交", "音乐", "影视"]);
        let social = db.app_groups().unwrap()[0].id;
        assert!(db.add_app(None, "VS Code", From::File("1.lnk")).unwrap());
        assert!(db.add_app(Some(social), "Discord", From::List("com.squirrel.Discord", Some("C:\\d.exe"))).unwrap());
        assert!(!db.add_app(Some(social), "discord", From::File("2.lnk")).unwrap(), "同一组里不重复");
        assert!(db.add_app(None, "Discord", From::File("3.lnk")).unwrap(), "两处都要也行");
        assert_eq!(db.apps(None).unwrap().len(), 2);
        assert_eq!(db.app_groups().unwrap()[0].apps[0].listed.as_deref(), Some("com.squirrel.Discord"));
        assert_eq!(db.app_groups().unwrap()[0].apps[0].target.as_deref(), Some("C:\\d.exe"));

        let code = db.apps(None).unwrap()[0].id;
        db.forget_app(code).unwrap();
        assert!(db.app(code).is_err());

        assert!(db.check_group(None, "音乐").is_err() && db.check_group(None, " ").is_err());
        assert!(db.check_group(Some(social), "社交").is_ok());
        let new = |name: &str| db.0.execute("INSERT INTO app_group (name) VALUES (?1)", [name]).unwrap();
        new("学车");
        db.add_app(Some(social), "QQ", From::File("4.lnk")).unwrap();
        db.forget_group(social).unwrap();
        assert_eq!(names(&db), ["音乐", "影视", "学车"]);
        // 删掉再建的不会用回旧编号，记着的开合状态不会串
        let last = db.app_groups().unwrap()[2].id;
        db.forget_group(last).unwrap();
        new("新的");
        assert!(db.app_groups().unwrap()[2].id > last);
    }
}
