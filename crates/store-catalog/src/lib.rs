use quick_xml::Reader;
use quick_xml::events::Event;
use store_core::{
    Application, ApplicationId, CategoryId, PackageId, PackageReference, Publisher, Screenshot,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("AppStream XML parsing failed: {0}")]
    Xml(#[from] quick_xml::Error),

    #[error("XML text decoding failed: {0}")]
    Decode(#[from] quick_xml::encoding::EncodingError),

    #[error("XML entity decoding failed: {0}")]
    Escape(#[from] quick_xml::escape::EscapeError),

    #[error("AppStream XML document ended before all elements were closed")]
    UnclosedDocument,

    #[error("AppStream XML contains mismatched closing element: {0}")]
    MismatchedElement(String),

    #[error("AppStream XML document type declarations are not supported")]
    UnsupportedDtd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedComponent {
    pub component_id: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogParseReport {
    pub applications: Vec<Application>,
    pub rejected: Vec<RejectedComponent>,
}

#[derive(Debug, Default)]
struct ComponentBuilder {
    component_type: Option<String>,
    id: Option<String>,
    name: Option<String>,
    summary: Option<String>,
    name_language_rank: u8,
    summary_language_rank: u8,
    active_localized_language: Option<String>,
    active_localized_tag: Option<String>,
    active_localized_text: String,
    description: String,
    developer_name: Option<String>,
    package_name: Option<String>,
    categories: Vec<CategoryId>,
    icon: Option<String>,
    active_icon_type: Option<String>,
    screenshots: Vec<Screenshot>,
    homepage: Option<String>,
    active_url_type: Option<String>,
    description_depth: usize,
    screenshot_depth: Option<usize>,
    screenshot_url: Option<String>,
    screenshot_image_rank: u8,
    active_screenshot_image_rank: u8,
    active_screenshot_image_text: String,
    screenshot_caption: Option<String>,
}

impl ComponentBuilder {
    fn finish(self) -> Result<Application, String> {
        let component_type = self.component_type.as_deref().unwrap_or("");

        if !matches!(component_type, "desktop-application" | "application") {
            return Err(format!("Unsupported component type: {component_type}"));
        }

        let id = self
            .id
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| "Missing component ID".to_string())?;

        let name = self
            .name
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| "Missing application name".to_string())?;

        let summary = self
            .summary
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| "Missing application summary".to_string())?;

        let package_name = self
            .package_name
            .filter(|value| valid_package_name(&value))
            .ok_or_else(|| "Missing or invalid RPM package mapping".to_string())?;

        Ok(Application {
            id: ApplicationId(id),
            name,
            summary,
            description: self.description.trim().to_string(),
            publisher: Publisher {
                name: self
                    .developer_name
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or_else(|| "Unknown publisher".to_string()),
                verified: false,
            },
            categories: self.categories,
            icon: self.icon,
            screenshots: self.screenshots,
            license: None,
            project_url: self.homepage,
            package: PackageReference {
                id: PackageId(package_name),
                available_version: None,
            },
        })
    }
}

fn valid_package_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 255
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+._-".contains(&byte))
}

fn local_name(name: &[u8]) -> String {
    let name = name.rsplit(|byte| *byte == b':').next().unwrap_or(name);
    String::from_utf8_lossy(name).into_owned()
}

fn attribute_value(
    element: &quick_xml::events::BytesStart<'_>,
    key: &[u8],
) -> Result<Option<String>, CatalogError> {
    for attribute in element.attributes() {
        let attribute =
            attribute.map_err(|error| CatalogError::Xml(quick_xml::Error::InvalidAttr(error)))?;

        if attribute.key.as_ref() == key {
            return Ok(Some(attribute.unescape_value()?.into_owned()));
        }
    }

    Ok(None)
}

fn language_rank(language: Option<&str>) -> u8 {
    match language {
        Some("C") => 4,
        Some(value)
            if value.eq_ignore_ascii_case("en")
                || value.to_ascii_lowercase().starts_with("en_")
                || value.to_ascii_lowercase().starts_with("en-") =>
        {
            3
        }
        None => 2,
        Some(_) => 1,
    }
}

fn preferred_localized_value(
    current: &mut Option<String>,
    current_rank: &mut u8,
    candidate: String,
    language: Option<&str>,
) {
    let rank = language_rank(language);

    if current.is_none() || rank > *current_rank {
        *current = Some(candidate);
        *current_rank = rank;
    }
}

fn append_text(target: &mut String, value: &str) {
    let value = value.trim();

    if value.is_empty() {
        return;
    }

    if !target.is_empty() {
        target.push(' ');
    }

    target.push_str(value);
}

fn record_text(component: &mut ComponentBuilder, stack: &[String], value: &str) {
    let Some(current) = stack.last().map(String::as_str) else {
        return;
    };

    if stack.iter().any(|item| item == "description") {
        append_text(&mut component.description, value);
        return;
    }

    if stack.last().map(String::as_str) == Some("image") && component.screenshot_depth.is_some() {
        append_text(&mut component.active_screenshot_image_text, value);
        return;
    }

    if matches!(
        component.active_localized_tag.as_deref(),
        Some("name" | "summary")
    ) {
        append_text(&mut component.active_localized_text, value);
        return;
    }

    match current {
        "id" => {
            if component.id.is_none() {
                component.id = Some(value.trim().to_string());
            }
        }
        "name" => {
            // The parser currently selects the first available name.
            if component.name.is_none() {
                component.name = Some(value.trim().to_string());
            }
        }
        "summary" => {
            if component.summary.is_none() {
                component.summary = Some(value.trim().to_string());
            }
        }
        "developer_name" => {
            if component.developer_name.is_none() {
                component.developer_name = Some(value.trim().to_string());
            }
        }
        "pkgname" => {
            if component.package_name.is_none() {
                component.package_name = Some(value.trim().to_string());
            }
        }
        "category" => {
            let category = value.trim();

            if !category.is_empty()
                && !component
                    .categories
                    .iter()
                    .any(|existing| existing.0 == category)
            {
                component.categories.push(CategoryId(category.to_string()));
            }
        }
        "icon" => {
            if component.active_icon_type.as_deref() == Some("stock")
                && component.icon.is_none()
                && !value.trim().is_empty()
            {
                component.icon = Some(value.trim().to_string());
            }
        }
        "caption" => {
            if component.screenshot_depth.is_some() {
                component.screenshot_caption = Some(value.trim().to_string());
            }
        }
        "url" => {
            if component.active_url_type.as_deref() == Some("homepage")
                && component.homepage.is_none()
                && !value.trim().is_empty()
            {
                component.homepage = Some(value.trim().to_string());
            }
        }
        _ => {}
    }
}

fn process_start(
    component: &mut ComponentBuilder,
    stack: &mut Vec<String>,
    element: &quick_xml::events::BytesStart<'_>,
) -> Result<(), CatalogError> {
    let tag = local_name(element.name().as_ref());

    if tag == "component" {
        component.component_type = attribute_value(element, b"type")?;
    }

    if tag == "name" || tag == "summary" {
        component.active_localized_tag = Some(tag.clone());
        component.active_localized_language = attribute_value(element, b"xml:lang")?;
        component.active_localized_text.clear();
    }

    if tag == "icon" {
        component.active_icon_type = attribute_value(element, b"type")?;
    }

    if tag == "url" {
        component.active_url_type = attribute_value(element, b"type")?;
    }

    if tag == "screenshot" {
        component.screenshot_depth = Some(stack.len() + 1);
        component.screenshot_url = None;
        component.screenshot_caption = None;
        component.screenshot_image_rank = 0;
        component.active_screenshot_image_rank = 0;
        component.active_screenshot_image_text.clear();
    }

    if tag == "image" && component.screenshot_depth.is_some() {
        let image_type = attribute_value(element, b"type")?;
        component.active_screenshot_image_rank = match image_type.as_deref() {
            Some("source") => 3,
            Some("thumbnail") => 2,
            _ => 1,
        };
        component.active_screenshot_image_text.clear();
    }

    if tag == "description" {
        component.description_depth = stack.len() + 1;
    }

    stack.push(tag);
    Ok(())
}

fn process_end(component: &mut ComponentBuilder, stack: &mut Vec<String>) {
    let Some(tag) = stack.pop() else {
        return;
    };

    if matches!(tag.as_str(), "name" | "summary") {
        let candidate = std::mem::take(&mut component.active_localized_text);
        let language = component.active_localized_language.take();

        if !candidate.trim().is_empty() {
            if tag == "name" {
                preferred_localized_value(
                    &mut component.name,
                    &mut component.name_language_rank,
                    candidate,
                    language.as_deref(),
                );
            } else {
                preferred_localized_value(
                    &mut component.summary,
                    &mut component.summary_language_rank,
                    candidate,
                    language.as_deref(),
                );
            }
        }

        component.active_localized_tag = None;
    }

    if tag == "image" && component.screenshot_depth.is_some() {
        let candidate = std::mem::take(&mut component.active_screenshot_image_text);
        let candidate = candidate.trim();

        if !candidate.is_empty()
            && component.active_screenshot_image_rank > component.screenshot_image_rank
        {
            component.screenshot_url = Some(candidate.to_string());
            component.screenshot_image_rank = component.active_screenshot_image_rank;
        }

        component.active_screenshot_image_rank = 0;
    }

    if tag == "screenshot" {
        if let Some(url) = component.screenshot_url.take() {
            component.screenshots.push(Screenshot {
                url,
                caption: component.screenshot_caption.take(),
            });
        }

        component.screenshot_depth = None;
        component.screenshot_image_rank = 0;
        component.active_screenshot_image_rank = 0;
        component.active_screenshot_image_text.clear();
    }

    if tag == "description" {
        component.description_depth = 0;
    }
}

fn process_empty(component: &mut ComponentBuilder, stack: &[String]) -> Result<(), CatalogError> {
    if stack.iter().any(|item| item == "description") {
        component.description_depth = stack.len();
    }

    Ok(())
}

pub fn parse_appstream(xml: &str) -> Result<CatalogParseReport, CatalogError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut report = CatalogParseReport::default();
    let mut component: Option<ComponentBuilder> = None;
    let mut stack: Vec<String> = Vec::new();
    let mut element_stack: Vec<String> = Vec::new();
    let mut xml_depth = 0usize;

    loop {
        match reader.read_event()? {
            Event::Start(element) => {
                xml_depth += 1;
                let tag = local_name(element.name().as_ref());
                element_stack.push(tag.clone());

                if tag == "component" {
                    component = Some(ComponentBuilder::default());
                    stack.clear();
                }

                if let Some(current) = component.as_mut() {
                    process_start(current, &mut stack, &element)?;
                }
            }

            Event::Empty(_) => {
                if let Some(current) = component.as_mut() {
                    process_empty(current, &stack)?;
                }
            }

            Event::Text(text) => {
                if let Some(current) = component.as_mut() {
                    let decoded = text.decode()?;
                    let unescaped = quick_xml::escape::unescape(&decoded)?;
                    record_text(current, &stack, &unescaped);
                }
            }

            Event::CData(text) => {
                if let Some(current) = component.as_mut() {
                    let decoded = text.decode()?;
                    record_text(current, &stack, &decoded);
                }
            }

            Event::GeneralRef(reference) => {
                if let Some(current) = component.as_mut() {
                    let value = if let Some(character) = reference.resolve_char_ref()? {
                        character.to_string()
                    } else {
                        let name = reference.decode()?;
                        quick_xml::escape::resolve_predefined_entity(&name)
                            .ok_or_else(|| {
                                CatalogError::Escape(
                                    quick_xml::escape::EscapeError::UnrecognizedEntity(
                                        0..name.len(),
                                        name.into_owned(),
                                    ),
                                )
                            })?
                            .to_string()
                    };

                    if stack.iter().any(|item| item == "description") {
                        current.description.push_str(&value);
                    } else {
                        record_text(current, &stack, &value);
                    }
                }
            }

            Event::End(element) => {
                xml_depth = xml_depth
                    .checked_sub(1)
                    .ok_or(CatalogError::UnclosedDocument)?;
                let tag = local_name(element.name().as_ref());

                let expected = element_stack.pop().ok_or(CatalogError::UnclosedDocument)?;

                if expected != tag {
                    return Err(CatalogError::MismatchedElement(format!(
                        "expected </{expected}> but found </{tag}>"
                    )));
                }

                if let Some(current) = component.as_mut() {
                    process_end(current, &mut stack);

                    if tag == "component" {
                        let completed = component.take().unwrap();
                        let component_id = completed.id.clone();

                        match completed.finish() {
                            Ok(application) => report.applications.push(application),
                            Err(reason) => {
                                report.rejected.push(RejectedComponent {
                                    component_id,
                                    reason,
                                });
                            }
                        }

                        stack.clear();
                    }
                }
            }

            Event::DocType(_) => return Err(CatalogError::UnsupportedDtd),

            Event::Eof => break,

            _ => {}
        }
    }

    if xml_depth != 0 || component.is_some() || !stack.is_empty() || !element_stack.is_empty() {
        return Err(CatalogError::UnclosedDocument);
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPSTREAM: &str = r#"
    <components version="0.15">
      <component type="desktop-application">
        <id>org.sorabbyngo.Example</id>
        <name>Example Application</name>
        <summary>A sample application</summary>
        <description>
          <p>An application that supports &amp; demonstrates parsing.</p>
        </description>
        <developer_name>Example Publisher</developer_name>
        <pkgname>sorabbyngo-example</pkgname>
        <categories>
          <category>Utility</category>
          <category>Development</category>
        </categories>
        <icon type="stock">example-icon</icon>
        <screenshots>
          <screenshot type="default">
            <image type="source">https://example.org/screenshot.png</image>
            <caption>Application window</caption>
          </screenshot>
        </screenshots>
        <url type="homepage">https://example.org</url>
      </component>
    </components>
    "#;

    #[test]
    fn parses_desktop_application_metadata() {
        let report = parse_appstream(APPSTREAM).unwrap();

        assert_eq!(report.applications.len(), 1);
        assert!(report.rejected.is_empty());

        let app = &report.applications[0];

        assert_eq!(app.id.0, "org.sorabbyngo.Example");
        assert_eq!(app.name, "Example Application");
        assert_eq!(app.publisher.name, "Example Publisher");
        assert!(!app.publisher.verified);
        assert_eq!(app.package.id.0, "sorabbyngo-example");
        assert_eq!(app.categories.len(), 2);
        assert_eq!(app.icon.as_deref(), Some("example-icon"));
        assert_eq!(app.screenshots.len(), 1);
        assert_eq!(app.project_url.as_deref(), Some("https://example.org"));
        assert!(app.description.contains("& demonstrates"));
    }

    #[test]
    fn prefers_source_screenshot_images_and_preserves_multiple_screenshots() {
        let xml = r#"
        <components>
          <component type="desktop-application">
            <id>org.example.Screenshots</id>
            <name>Screenshot Test</name>
            <summary>Tests screenshot selection</summary>
            <pkgname>example-screenshots</pkgname>
            <screenshots>
              <screenshot type="default">
                <image type="thumbnail">https://example.org/thumb.png</image>
                <image type="source">https://example.org/full.png</image>
                <caption>First screenshot</caption>
              </screenshot>
              <screenshot>
                <image type="source">https://example.org/second.png</image>
                <caption>Second screenshot</caption>
              </screenshot>
            </screenshots>
          </component>
        </components>
        "#;

        let report = parse_appstream(xml).unwrap();
        assert_eq!(report.applications.len(), 1);

        let screenshots = &report.applications[0].screenshots;
        assert_eq!(screenshots.len(), 2);
        assert_eq!(screenshots[0].url, "https://example.org/full.png");
        assert_eq!(screenshots[0].caption.as_deref(), Some("First screenshot"));
        assert_eq!(screenshots[1].url, "https://example.org/second.png");
        assert_eq!(screenshots[1].caption.as_deref(), Some("Second screenshot"));
    }

    #[test]
    fn accepts_stock_icons_and_homepage_urls_only() {
        let xml = r#"
        <components>
          <component type="desktop-application">
            <id>org.example.Metadata</id>
            <name>Metadata Test</name>
            <summary>Tests icon and URL filtering</summary>
            <pkgname>example-metadata</pkgname>
            <icon type="cached">cached-icon.png</icon>
            <icon type="remote">https://example.org/icon.png</icon>
            <icon type="stock">example-stock-icon</icon>
            <url type="help">https://example.org/help</url>
            <url type="homepage">https://example.org/home</url>
          </component>
        </components>
        "#;

        let report = parse_appstream(xml).unwrap();
        assert_eq!(report.applications.len(), 1);

        let app = &report.applications[0];
        assert_eq!(app.icon.as_deref(), Some("example-stock-icon"));
        assert_eq!(app.project_url.as_deref(), Some("https://example.org/home"));
    }

    #[test]
    fn prefers_canonical_and_english_localized_metadata() {
        let xml = r#"
        <components>
          <component type="desktop-application">
            <id>org.example.Localized</id>
            <name xml:lang="fr">Application française</name>
            <name xml:lang="en_US">English Application</name>
            <name xml:lang="C">Canonical Application</name>
            <summary>Unlocalized summary</summary>
            <summary xml:lang="fr">Résumé français</summary>
            <summary xml:lang="en">English summary</summary>
            <pkgname>example-localized</pkgname>
          </component>
        </components>
        "#;

        let report = parse_appstream(xml).unwrap();
        assert_eq!(report.applications.len(), 1);

        let app = &report.applications[0];
        assert_eq!(app.name, "Canonical Application");
        assert_eq!(app.summary, "English summary");
    }

    #[test]
    fn prefers_english_when_canonical_name_is_absent() {
        let xml = r#"
        <components>
          <component type="desktop-application">
            <id>org.example.English</id>
            <name xml:lang="fr">Application française</name>
            <name xml:lang="en_GB">English Application</name>
            <summary xml:lang="en">English summary</summary>
            <pkgname>example-english</pkgname>
          </component>
        </components>
        "#;

        let report = parse_appstream(xml).unwrap();
        assert_eq!(report.applications.len(), 1);

        let app = &report.applications[0];
        assert_eq!(app.name, "English Application");
        assert_eq!(app.summary, "English summary");
    }

    #[test]
    fn rejects_components_without_rpm_package_mapping() {
        let xml = r#"
        <components>
          <component type="desktop-application">
            <id>org.example.App</id>
            <name>Example</name>
            <summary>Example application</summary>
          </component>
        </components>
        "#;

        let report = parse_appstream(xml).unwrap();

        assert!(report.applications.is_empty());
        assert_eq!(report.rejected.len(), 1);
        assert!(report.rejected[0].reason.contains("RPM package mapping"));
    }

    #[test]
    fn ignores_non_application_components() {
        let xml = r#"
        <components>
          <component type="operating-system">
            <id>org.example.OS</id>
            <name>Example OS</name>
            <summary>An operating system</summary>
            <pkgname>example-os</pkgname>
          </component>
        </components>
        "#;

        let report = parse_appstream(xml).unwrap();

        assert!(report.applications.is_empty());
        assert_eq!(report.rejected.len(), 1);
    }

    #[test]
    fn rejects_invalid_package_names() {
        let xml = r#"
        <components>
          <component type="desktop-application">
            <id>org.example.App</id>
            <name>Example</name>
            <summary>Example application</summary>
            <pkgname>invalid package name</pkgname>
          </component>
        </components>
        "#;

        let report = parse_appstream(xml).unwrap();

        assert!(report.applications.is_empty());
        assert_eq!(report.rejected.len(), 1);
    }

    #[test]
    fn rejects_mismatched_closing_elements() {
        let xml = r#"
        <components>
          <component type="desktop-application">
            <id>org.example.Invalid</id>
            <name>Invalid</summary>
          </component>
        </components>
        "#;

        let error = parse_appstream(xml).unwrap_err();

        match error {
            CatalogError::Xml(xml_error) => {
                assert!(
                    format!("{xml_error:?}").contains("MismatchedEndTag"),
                    "Unexpected XML error: {xml_error:?}"
                );
            }
            other => panic!("Expected quick-xml mismatched-tag error, got: {other:?}"),
        }
    }

    #[test]
    fn rejects_document_type_declarations() {
        let xml = r#"<!DOCTYPE components [
          <!ENTITY example "unsafe">
        ]>
        <components>
          <component type="desktop-application">
            <id>org.example.Dtd</id>
            <name>Example</name>
            <summary>Example application</summary>
            <pkgname>example-dtd</pkgname>
          </component>
        </components>"#;

        let error = parse_appstream(xml).unwrap_err();
        assert!(matches!(error, CatalogError::UnsupportedDtd));
    }

    #[test]
    fn reports_malformed_xml() {
        let result = parse_appstream("<components><component>");

        assert!(result.is_err());
    }
}
