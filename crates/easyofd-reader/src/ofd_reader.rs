//! OFD 文档读取器。

use std::fs::File;
use std::io::{Cursor, Read, Seek};

use easyofd_core::{ContentObject, OfdError, OfdMetadata, OfdPage, OfdResult};
use easyofd_package::validate_archive;
use time::{
    Date, OffsetDateTime, PlainDateTime, format_description::well_known::Rfc3339,
    macros::format_description,
};

use crate::parser::{
    doc_path, parse_document_entry, parse_document_resources, parse_ofd_entry, parse_page_entry,
};
use crate::read_options::ReadOptions;

/// OFD 文档读取器。
pub struct OfdReader {
    text_runs: Vec<OfdResult<Vec<crate::TextRenderRun>>>,
    pages: Vec<OfdPage>,
    metadata: OfdMetadata,
    /// 原始 ZIP 中不由写入器重新生成的条目（模板页、注释、附件、
    /// 签名、自定义标签等容器内容），用于无损 roundtrip。
    raw_entries: Vec<(String, Vec<u8>)>,
    /// 原始 OFD.xml 完整 XML 文本（roundtrip 保真用）。
    raw_ofd_xml: Option<String>,
    /// 原始 Document.xml 完整 XML 文本（roundtrip 保真用）。
    raw_document_xml: Option<String>,
}

impl OfdReader {
    /// 从文件路径打开并解析 OFD 文件。
    ///
    /// # 错误
    ///
    /// 文件无法读取或包含无效 OFD 数据时返回错误。
    pub fn open(path: impl AsRef<std::path::Path>) -> OfdResult<Self> {
        Self::open_with_options(path, ReadOptions::default())
    }

    /// 使用指定选项打开 OFD 文件。
    ///
    /// # 错误
    ///
    /// 文件、ZIP 包或 XML 无效时返回错误。
    pub fn open_with_options(
        path: impl AsRef<std::path::Path>,
        options: ReadOptions,
    ) -> OfdResult<Self> {
        let file = File::open(path)?;
        Self::from_seek(file, options)
    }

    /// 从内存字节数组解析 OFD 文件。
    ///
    /// # 错误
    ///
    /// 数据无效时返回错误。
    pub fn from_bytes(data: &[u8]) -> OfdResult<Self> {
        Self::from_seek(Cursor::new(data), ReadOptions::default())
    }

    /// 从实现 `Read + Seek` 的输入读取文档。
    ///
    /// # 错误
    ///
    /// ZIP 包或 XML 无效时返回错误。
    pub fn from_seek<R: Read + Seek>(source: R, options: ReadOptions) -> OfdResult<Self> {
        let mut pages = Vec::new();
        let mut text_runs = Vec::new();
        let mut raw_entries = Vec::new();
        let (metadata, raw_ofd_xml, raw_document_xml) = visit_archive(
            source,
            options,
            |_, page, runs| {
                text_runs.push(runs);
                pages.push(page);
                Ok(())
            },
            &mut raw_entries,
        )?;
        Ok(Self {
            text_runs,
            pages,
            metadata,
            raw_entries,
            raw_ofd_xml,
            raw_document_xml,
        })
    }

    /// 逐页访问文件，不在内存中保留已经处理过的页面。
    ///
    /// 回调页码从 1 开始。回调返回错误时立即停止解析。
    ///
    /// # 错误
    ///
    /// 文件、ZIP、XML 或页面回调失败时返回错误。
    pub fn visit_path(
        path: impl AsRef<std::path::Path>,
        options: ReadOptions,
        mut visitor: impl FnMut(usize, OfdPage) -> OfdResult<()>,
    ) -> OfdResult<usize> {
        let mut count = 0usize;
        let mut raw_entries = Vec::new();
        let _ = visit_archive(
            File::open(path)?,
            options,
            |page_number, page, _| {
                count += 1;
                visitor(page_number, page)
            },
            &mut raw_entries,
        )?;
        Ok(count)
    }

    /// 获取指定零基页面的绘制文字数据，返回索引越界错误。
    pub fn text_render_runs(&self, page_index: usize) -> OfdResult<&[crate::TextRenderRun]> {
        match self.text_runs.get(page_index) {
            Some(Ok(runs)) => Ok(runs),
            Some(Err(error)) => Err(OfdError::Xml(error.to_string())),
            None => Err(OfdError::Xml("页面索引越界".into())),
        }
    }

    /// 文档页数。
    #[must_use]
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// 所有已解析的页面。
    #[must_use]
    pub fn pages(&self) -> &[OfdPage] {
        &self.pages
    }

    /// 文档元数据（从 OFD.xml 提取）。
    #[must_use]
    pub fn metadata(&self) -> &OfdMetadata {
        &self.metadata
    }

    /// 原始 ZIP 中不由写入器重新生成的条目（按名字排序），可用于无损
    /// roundtrip：读取后把这些条目原样写回。
    ///
    /// 排除了 `OFD.xml`、`Document.xml`、`DocumentRes.xml`、`PublicRes.xml`、
    /// 页面内容以及写入器按自身命名规则生成的图片资源。
    #[must_use]
    pub fn raw_entries(&self) -> &[(String, Vec<u8>)] {
        &self.raw_entries
    }

    /// 原始 OFD.xml 完整 XML 文本（roundtrip 保真用）。
    ///
    /// 传给 [`OfdWriter::set_raw_ofd_xml`] 可让 writer 原样输出 OFD.xml，
    /// 从而保证 Version、xmlns URI、DocType、DocInfo 子元素顺序等
    /// 全部与原始一致。
    #[must_use]
    pub fn raw_ofd_xml(&self) -> Option<&str> {
        self.raw_ofd_xml.as_deref()
    }

    /// 原始 Document.xml 完整 XML 文本（roundtrip 保真用）。
    ///
    /// 传给 [`OfdWriter::set_raw_document_xml`] 可让 writer 原样输出
    /// Document.xml，从而保证 CommonData 子元素顺序、Page ID、MaxUnitID、
    /// PhysicalBox 原始文本、命名空间 URI 等全部与原始一致。
    #[must_use]
    pub fn raw_document_xml(&self) -> Option<&str> {
        self.raw_document_xml.as_deref()
    }

    /// 从所有页面提取文本，每页一个 `String`。
    #[must_use]
    pub fn extract_text(&self) -> Vec<String> {
        self.pages.iter().map(page_text).collect()
    }

    /// 提取所有文本并合并为单个字符串，以页面分隔符分隔。
    #[must_use]
    pub fn extract_all_text(&self) -> String {
        self.extract_text().join("\n---\n")
    }
}

fn visit_archive<R: Read + Seek>(
    source: R,
    options: ReadOptions,
    mut visitor: impl FnMut(usize, OfdPage, OfdResult<Vec<crate::TextRenderRun>>) -> OfdResult<()>,
    raw_entries: &mut Vec<(String, Vec<u8>)>,
) -> OfdResult<(OfdMetadata, Option<String>, Option<String>)> {
    let mut archive = zip::ZipArchive::new(source).map_err(|e| OfdError::Zip(e.to_string()))?;
    validate_archive(&mut archive, options.package_limits)?;

    let ofd_entry = parse_ofd_entry(&mut archive)?;
    let doc_dir = &ofd_entry.doc_dir;
    let document_entry = parse_document_entry(&mut archive, doc_dir, &ofd_entry.document_file)?;
    let page_refs = &document_entry.pages;
    let resources = parse_document_resources(
        &mut archive,
        doc_dir,
        document_entry.document_res.as_deref(),
    )?;

    // Collect entries that the writer will not regenerate, so a roundtrip
    // can carry them over verbatim (template pages, annotations, attachments,
    // signatures, custom tags and their payload files).  This runs after
    // parsing OFD.xml so the writer-regenerated set can exclude the actual
    // document file name (e.g. "Document_0.xml").
    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| OfdError::Zip(e.to_string()))?;
        let name = file
            .name()
            .map_err(|e| OfdError::Zip(e.to_string()))?
            .into_owned();
        if !writer_regenerates(&name, doc_dir, &ofd_entry.document_file) {
            // Clamp the preallocation hint to a sane bound on 32-bit targets.
            let capacity = usize::try_from(file.size()).unwrap_or(usize::MAX);
            let mut data = Vec::with_capacity(capacity);
            std::io::Read::read_to_end(&mut file, &mut data).map_err(OfdError::Io)?;
            raw_entries.push((name, data));
        }
    }

    for (index, page_loc) in page_refs.iter().enumerate() {
        let page_number = index + 1;
        if options.first_page.is_some_and(|first| page_number < first)
            || options.last_page.is_some_and(|last| page_number > last)
        {
            continue;
        }
        let page_path = doc_path(doc_dir, page_loc);
        let page = parse_page_entry(&mut archive, &page_path, doc_dir, &resources)?;
        let bytes = crate::parser::read_zip_entry(&mut archive, &page_path)?;
        let root = easyofd_core::parse_xml_to_nodes(
            std::str::from_utf8(&bytes).map_err(|e| OfdError::Xml(e.to_string()))?,
        )
        .map_err(OfdError::Xml)?;
        let runs = crate::text_render_parser::parse_runs(
            &mut archive,
            doc_dir,
            &document_entry.raw_xml,
            &page_path,
            &root,
            &resources.keys().cloned().collect(),
        );
        visitor(page_number, page, runs)?;
    }
    // Parse date strings into plain date-time values if present. Accepts ISO formats
    // ("2024-05-31", "2024-05-31T00:00:00") and PDF-style dates
    // ("D:20220708103442+02'34'") that WPS-generated OFD files use.
    // 原始文本保留：roundtrip 时 writer 优先使用 raw 原样输出，避免格式偏差。
    let creation_date_raw = ofd_entry.creation_date.clone();
    let mod_date_raw = ofd_entry.mod_date.clone();
    let mod_date = ofd_entry.mod_date.as_deref().and_then(parse_ofd_date);
    let creation_date = ofd_entry.creation_date.as_deref().and_then(parse_ofd_date);

    let metadata = OfdMetadata {
        doc_id: ofd_entry.doc_id,
        title: ofd_entry.title,
        author: ofd_entry.author,
        creator: ofd_entry.creator,
        creator_version: ofd_entry.creator_version,
        mod_date,
        mod_date_raw,
        creation_date,
        creation_date_raw,
        max_unit_id: ofd_entry.max_unit_id,
        bookmarks: document_entry.bookmarks,
        outlines: document_entry.outlines,
        custom_datas: ofd_entry.custom_datas,
        doc_usage: ofd_entry.doc_usage,
        keywords: ofd_entry.keywords,
        subject: ofd_entry.subject,
        application_box: document_entry.application_box,
        content_box: document_entry.content_box,
        clip_box: document_entry.clip_box,
        bleed_box: document_entry.bleed_box,
        trim_box: document_entry.trim_box,
        signatures_path: ofd_entry.signatures_path,
        template_pages: document_entry.template_pages,
        annotations_path: document_entry.annotations_path,
        attachments_path: document_entry.attachments_path,
        custom_tags_path: document_entry.custom_tags_path,
        page_area_present: document_entry.page_area_present,
        doc_dir: ofd_entry.doc_dir.clone(),
        document_file: ofd_entry.document_file,
        document_res: document_entry.document_res,
        document_res_element_present: document_entry.document_res_element_present,
        permissions: document_entry.permissions,
        public_res_present: {
            let target = format!("{doc_dir}/PublicRes.xml");
            archive.by_name(&target).is_ok()
        },
        public_res_element_present: document_entry.public_res_element_present,
        ..OfdMetadata::default()
    };

    Ok((
        metadata,
        Some(ofd_entry.raw_xml),
        Some(document_entry.raw_xml),
    ))
}

/// 判断某 ZIP 条目是否由 `OfdWriter` 在写出时重新生成。
///
/// 这些条目在 roundtrip 时不应原样复制（否则会产生重复条目）：
/// 文档主文件（`Document.xml` 或非标准名如 `Document_0.xml`）、页面内容，
/// 以及写入器按自身命名规则（`{doc_dir}/Res/Image_N.*`）生成的图片资源。
///
/// 注意：`DocumentRes.xml` 不在此列——写入器只在有图片时生成它，未引用
/// 的残留 `DocumentRes.xml`（多文档样本中常见）应原样保留；写入器生成时
/// 会在写出阶段按名字去重。
fn writer_regenerates(name: &str, doc_dir: &str, document_file: &str) -> bool {
    if name == "OFD.xml"
        || name == format!("{doc_dir}/{document_file}")
        || name.ends_with("/PublicRes.xml")
        // Only page content files are regenerated; directory entries such
        // as "Doc_0/Pages/Page_0/" must be preserved verbatim.
        || (name.contains(&format!("/{doc_dir}/Pages/Page_"))
            && name.ends_with("/Content.xml"))
    {
        return true;
    }
    // Writer-assigned image names: {doc_dir}/Res/Image_N.<ext>
    let prefix = format!("{doc_dir}/Res/Image_");
    if let Some(rest) = name.strip_prefix(&prefix) {
        return !rest.is_empty()
            && rest
                .rsplit_once('.')
                .is_some_and(|(idx, _)| idx.chars().all(|c| c.is_ascii_digit()));
    }
    false
}

/// 解析 OFD 文档日期字符串为无时区日期时间。
///
/// 支持多种输入：RFC3339 带时区（`"2021-05-28T12:50:45+08:00"`）、
/// ISO（`"2024-05-31T00:00:00"`、`"2020-12-08 18:17:21"`）、裸日期
/// （`"2024-05-31"`、无前导零的 `"2023-7-12"`），以及 WPS 生成文件中
/// 出现的 PDF 风格日期（`"D:20220708103442+02'34'"`）。
fn parse_ofd_date(s: &str) -> Option<PlainDateTime> {
    if let Ok(dt) = OffsetDateTime::parse(s, &Rfc3339) {
        let utc = dt.to_utc();
        return Some(PlainDateTime::new(utc.date(), utc.time()));
    }
    for format in [
        format_description!(
            "[year]-[month padding:none]-[day padding:none]T[hour padding:none]:[minute padding:none]:[second padding:none]"
        ),
        format_description!(
            "[year]-[month padding:none]-[day padding:none] [hour padding:none]:[minute padding:none]:[second padding:none]"
        ),
    ] {
        if let Ok(dt) = PlainDateTime::parse(s, format) {
            return Some(dt);
        }
    }
    if let Ok(date) = Date::parse(
        s,
        format_description!("[year]-[month padding:none]-[day padding:none]"),
    ) {
        return Some(date.midnight());
    }
    // PDF-style date ("D:20220708103442+02'34'"): extract the leading run of
    // digits (YYYYMMDDHHMMSS) and ignore the timezone offset.
    let digits: String = s
        .strip_prefix("D:")
        .or_else(|| s.strip_prefix('D'))
        .unwrap_or(s)
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    PlainDateTime::parse(
        &digits[..digits.len().min(14)],
        format_description!("[year][month][day][hour][minute][second padding:none]"),
    )
    .ok()
}

/// 将页面上所有文本对象合并为一个字符串。
pub(crate) fn page_text(page: &OfdPage) -> String {
    page.content
        .iter()
        .filter_map(|obj| {
            if let ContentObject::Text(t) = obj {
                Some(t.text.as_str())
            } else {
                None
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod date_tests {
    use easyofd_core::model::creation_date::CreationDate;

    use super::parse_ofd_date;

    #[test]
    fn ofd_date_formats_keep_the_existing_time_values() {
        for (source, expected) in [
            ("2021-05-28T12:50:45+08:00", "2021-05-28T04:50:45"),
            ("2024-05-31T12:34:56", "2024-05-31T12:34:56"),
            ("2020-12-08 18:17:21", "2020-12-08T18:17:21"),
            ("2023-7-12", "2023-07-12T00:00:00"),
            ("D:20220708103442+02'34'", "2022-07-08T10:34:42"),
        ] {
            let date = parse_ofd_date(source).expect("应支持已有 OFD 日期格式");
            assert_eq!(CreationDate::new(date).to_iso(), expected, "{source}");
        }
        assert!(parse_ofd_date("2024-02-30").is_none());
    }
}
