//! OFD 创建/修改日期。
//!
//! 对应 Java: org.ofdrw.core.basicStructure.ofd.docInfo.CT_DocInfo (CreationDate/ModDate)

use time::{
    Date, PlainDateTime, format_description::StaticFormatDescription, macros::format_description,
};

/// 读入秒级 OFD 日期时间，兼容未补零的日期和时间分量。
pub(crate) const OFD_DATETIME_INPUT: StaticFormatDescription = format_description!(
    "[year]-[month padding:none]-[day padding:none]T[hour padding:none]:[minute padding:none]:[second padding:none]"
);

/// 日期时间值（ofd:CreationDate / ofd:ModDate）。
///
/// 对应 Java: ofdrw CreationDate/ModDate 字段。
/// 支持 ISO 格式 "2024-05-31T00:00:00" 和日期格式 "2024-05-31"。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreationDate {
    /// 解析后的日期时间值。
    pub value: PlainDateTime,
}

impl CreationDate {
    /// 从无时区的日期时间创建。
    pub fn new(value: PlainDateTime) -> Self {
        Self { value }
    }

    /// 从 ISO 字符串解析。
    ///
    /// 支持 "2024-05-31T00:00:00" 和 "2024-05-31" 格式。
    pub fn parse(s: &str) -> Option<Self> {
        let value = PlainDateTime::parse(s, OFD_DATETIME_INPUT)
            .or_else(|_| {
                Date::parse(
                    s,
                    format_description!("[year]-[month padding:none]-[day padding:none]"),
                )
                .map(Date::midnight)
            })
            .ok()?;
        Some(Self { value })
    }

    /// 转换为 ISO 字符串。
    #[must_use]
    pub fn to_iso(&self) -> String {
        self.value
            .format(format_description!(
                "[year]-[month]-[day]T[hour]:[minute]:[second]"
            ))
            .expect("OFD 日期时间包含 ISO 格式所需的全部分量")
    }
}
