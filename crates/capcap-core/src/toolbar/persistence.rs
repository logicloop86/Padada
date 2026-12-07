//! 落盘格式：工具 id 字符串数组（枚举改名也能读回旧配置）。

use super::{ToolbarItem, ToolbarLayout};

// ===================== 落盘（serde）=====================
//
// 落盘格式刻意用「id 字符串数组」而不是枚举名：
// 枚举改了名字、加了变体，老配置文件依然能读，未知 id 直接丢弃后重新规范化。

impl serde::Serialize for ToolbarLayout {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = serializer.serialize_struct("ToolbarLayout", 3)?;
        let ids = |v: &Vec<ToolbarItem>| v.iter().map(|i| i.id().to_string()).collect::<Vec<_>>();
        st.serialize_field("primary", &ids(&self.primary))?;
        st.serialize_field("side", &ids(&self.side))?;
        st.serialize_field("hidden", &ids(&self.hidden))?;
        st.end()
    }
}

impl<'de> serde::Deserialize<'de> for ToolbarLayout {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        struct Raw {
            #[serde(default)]
            primary: Vec<String>,
            #[serde(default)]
            side: Vec<String>,
            #[serde(default)]
            hidden: Vec<String>,
        }
        let raw = Raw::deserialize(deserializer)?;
        let conv = |v: Vec<String>| -> Vec<ToolbarItem> {
            v.iter().filter_map(|s| ToolbarItem::from_id(s)).collect()
        };
        // 老配置缺项时 normalized() 会补全，保证「每个工具恰好一次」
        Ok(ToolbarLayout {
            primary: conv(raw.primary),
            side: conv(raw.side),
            hidden: conv(raw.hidden),
        }
        .normalized())
    }
}
