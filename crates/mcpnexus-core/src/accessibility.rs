use atspi::{
    AccessibilityConnection,
    proxy::{
        accessible::AccessibleProxy, action::ActionProxy, component::ComponentProxy,
        editable_text::EditableTextProxy, text::TextProxy,
    },
};
use serde_json::{Value, json};
use std::time::Duration;

fn parse_id(id: &str) -> Result<(&str, &str), String> {
    let (bus, path) = id
        .split_once('|')
        .ok_or_else(|| "accessibility element ID must contain bus|object-path".to_owned())?;
    if !bus.starts_with(':') || !path.starts_with('/') || path.contains('|') {
        return Err("accessibility element ID is malformed".into());
    }
    Ok((bus, path))
}

fn element_id(bus: &str, path: &str) -> String {
    format!("{bus}|{path}")
}

async fn connect() -> Result<AccessibilityConnection, String> {
    tokio::time::timeout(Duration::from_secs(5), AccessibilityConnection::new())
        .await
        .map_err(|_| "AT-SPI2 connection timed out".to_owned())?
        .map_err(|error| format!("AT-SPI2 is unavailable: {error}"))
}

async fn accessible<'a>(
    connection: &'a AccessibilityConnection,
    bus: &str,
    path: &str,
) -> Result<AccessibleProxy<'a>, String> {
    let builder = AccessibleProxy::builder(connection.connection())
        .destination(bus.to_owned())
        .map_err(|error| error.to_string())?;
    builder
        .path(path.to_owned())
        .map_err(|error| error.to_string())?
        .build()
        .await
        .map_err(|error| error.to_string())
}

pub async fn status() -> Value {
    match connect().await {
        Ok(_) => json!({
            "available":true,
            "backend":"AT-SPI2",
            "session_bus":true
        }),
        Err(error) => json!({
            "available":false,
            "backend":"AT-SPI2",
            "error":error
        }),
    }
}

pub async fn tree(args: &Value) -> Result<Value, String> {
    tokio::time::timeout(Duration::from_secs(30), tree_snapshot(args))
        .await
        .map_err(|_| "AT-SPI tree request timed out after 30 seconds".to_owned())?
}

async fn tree_snapshot(args: &Value) -> Result<Value, String> {
    let max_depth = args
        .get("max_depth")
        .and_then(Value::as_u64)
        .unwrap_or(6)
        .clamp(1, 8) as usize;
    let max_nodes = args
        .get("max_nodes")
        .and_then(Value::as_u64)
        .unwrap_or(200)
        .clamp(1, 500) as usize;
    let connection = connect().await?;
    let root = connection
        .root_accessible_on_registry()
        .await
        .map_err(|error| error.to_string())?;
    let roots = root
        .get_children()
        .await
        .map_err(|error| error.to_string())?;
    let mut stack = Vec::new();
    for object in roots.iter().rev() {
        if let Some(bus) = object.name_as_str() {
            stack.push((bus.to_owned(), object.path_as_str().to_owned(), 0_usize));
        }
    }

    let mut nodes = Vec::new();
    let mut truncated = false;
    while let Some((bus, path, depth)) = stack.pop() {
        if nodes.len() >= max_nodes {
            truncated = true;
            break;
        }
        let proxy = match accessible(&connection, &bus, &path).await {
            Ok(proxy) => proxy,
            Err(error) => {
                nodes.push(json!({
                    "id":element_id(&bus,&path),
                    "error":error,
                    "depth":depth
                }));
                continue;
            }
        };
        let name = proxy.name().await.unwrap_or_default();
        let role = proxy.get_role_name().await.unwrap_or_default();
        let description = proxy.description().await.unwrap_or_default();
        let children = proxy.get_children().await.unwrap_or_default();
        nodes.push(json!({
            "id":element_id(&bus,&path),
            "name":name,
            "role":role,
            "description":description,
            "child_count":children.len(),
            "depth":depth
        }));
        if depth < max_depth {
            for child in children.into_iter().rev() {
                if let Some(child_bus) = child.name_as_str() {
                    stack.push((
                        child_bus.to_owned(),
                        child.path_as_str().to_owned(),
                        depth + 1,
                    ));
                }
            }
        } else if !children.is_empty() {
            truncated = true;
        }
    }

    Ok(json!({
        "nodes":nodes,
        "root_applications":roots.len(),
        "max_depth":max_depth,
        "max_nodes":max_nodes,
        "truncated":truncated
    }))
}

pub async fn info(args: &Value) -> Result<Value, String> {
    let id = args
        .get("element_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string argument: element_id".to_owned())?;
    let (bus, path) = parse_id(id)?;
    let connection = connect().await?;
    let proxy = accessible(&connection, bus, path).await?;
    let children = proxy.get_children().await.unwrap_or_default();
    let actions = match ActionProxy::builder(connection.connection())
        .destination(bus.to_owned())
        .map_err(|error| error.to_string())?
        .path(path.to_owned())
        .map_err(|error| error.to_string())?
        .build()
        .await
    {
        Ok(proxy) => proxy.get_actions().await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    Ok(json!({
        "element_id":id,
        "name":proxy.name().await.unwrap_or_default(),
        "role":proxy.get_role_name().await.unwrap_or_default(),
        "description":proxy.description().await.unwrap_or_default(),
        "child_count":children.len(),
        "actions":actions.iter().map(|action| json!({
            "name":&action.name,
            "description":&action.description,
            "keybinding":&action.keybinding
        })).collect::<Vec<_>>()
    }))
}

pub async fn action(args: &Value) -> Result<Value, String> {
    let id = args
        .get("element_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string argument: element_id".to_owned())?;
    let action_name = args
        .get("action")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string argument: action".to_owned())?;
    let (bus, path) = parse_id(id)?;
    let connection = connect().await?;
    let proxy = ActionProxy::builder(connection.connection())
        .destination(bus.to_owned())
        .map_err(|error| error.to_string())?
        .path(path.to_owned())
        .map_err(|error| error.to_string())?
        .build()
        .await
        .map_err(|error| format!("element does not expose AT-SPI Action: {error}"))?;
    let actions = proxy
        .get_actions()
        .await
        .map_err(|error| error.to_string())?;
    let index = actions
        .iter()
        .position(|candidate| candidate.name.eq_ignore_ascii_case(action_name))
        .ok_or_else(|| format!("element does not expose action: {action_name}"))?;
    let success = proxy
        .do_action(index as i32)
        .await
        .map_err(|error| error.to_string())?;
    Ok(json!({"element_id":id,"action":action_name,"success":success}))
}

pub async fn focus(args: &Value) -> Result<Value, String> {
    let id = args
        .get("element_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string argument: element_id".to_owned())?;
    let (bus, path) = parse_id(id)?;
    let connection = connect().await?;
    let proxy = ComponentProxy::builder(connection.connection())
        .destination(bus.to_owned())
        .map_err(|error| error.to_string())?
        .path(path.to_owned())
        .map_err(|error| error.to_string())?
        .build()
        .await
        .map_err(|error| format!("element does not expose AT-SPI Component: {error}"))?;
    let success = proxy
        .grab_focus()
        .await
        .map_err(|error| error.to_string())?;
    Ok(json!({"element_id":id,"focused":success}))
}

pub async fn read_text(args: &Value) -> Result<Value, String> {
    let id = args
        .get("element_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string argument: element_id".to_owned())?;
    let (bus, path) = parse_id(id)?;
    let connection = connect().await?;
    let proxy = TextProxy::builder(connection.connection())
        .destination(bus.to_owned())
        .map_err(|error| error.to_string())?
        .path(path.to_owned())
        .map_err(|error| error.to_string())?
        .build()
        .await
        .map_err(|error| format!("element does not expose AT-SPI Text: {error}"))?;
    let character_count = proxy
        .character_count()
        .await
        .map_err(|error| error.to_string())?
        .clamp(0, 50000);
    let text = proxy
        .get_text(0, character_count)
        .await
        .map_err(|error| error.to_string())?;
    Ok(json!({"element_id":id,"text":text,"characters":character_count}))
}

pub async fn set_text(args: &Value) -> Result<Value, String> {
    let id = args
        .get("element_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string argument: element_id".to_owned())?;
    let text = args
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string argument: text".to_owned())?;
    if text.len() > 50000 {
        return Err("text exceeds the 50,000-byte limit".into());
    }
    let (bus, path) = parse_id(id)?;
    let connection = connect().await?;
    let proxy = EditableTextProxy::builder(connection.connection())
        .destination(bus.to_owned())
        .map_err(|error| error.to_string())?
        .path(path.to_owned())
        .map_err(|error| error.to_string())?
        .build()
        .await
        .map_err(|error| format!("element does not expose AT-SPI EditableText: {error}"))?;
    let success = proxy
        .set_text_contents(text)
        .await
        .map_err(|error| error.to_string())?;
    Ok(json!({"element_id":id,"updated":success}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessibility_ids_round_trip() {
        let id = element_id(":1.42", "/org/example/button");
        assert_eq!(parse_id(&id).unwrap(), (":1.42", "/org/example/button"));
    }

    #[test]
    fn malformed_accessibility_ids_are_rejected() {
        assert!(parse_id("not-an-id").is_err());
        assert!(parse_id("well.known.name|/path").is_err());
        assert!(parse_id(":1.2|relative/path").is_err());
    }
}
