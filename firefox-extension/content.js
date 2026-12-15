browser.runtime.onMessage.addListener(async message => {
  if (!message || typeof message.type !== "string") return undefined;

  if (message.type === "read") {
    return {
      title: document.title,
      url: location.href,
      text: (document.body?.innerText ?? "").slice(0, 50000)
    };
  }

  if (message.type === "click") {
    let element = null;
    if (typeof message.selector === "string" && message.selector.trim()) {
      element = document.querySelector(message.selector);
    } else if (typeof message.text === "string" && message.text.trim()) {
      const candidates = document.querySelectorAll(
        "button,a,input[type=button],input[type=submit],[role=button]"
      );
      element = Array.from(candidates).find(node =>
        (node.innerText ?? node.value ?? "").trim() === message.text.trim()
      ) ?? null;
    } else {
      throw new Error("A CSS selector or exact visible text is required");
    }
    if (!element) throw new Error("No matching clickable element was found");
    element.click();
    return { clicked: true, tag_name: element.tagName.toLowerCase() };
  }

  if (message.type === "fill") {
    const element = document.querySelector(message.selector);
    if (!element) throw new Error("No element matched the selector");
    if (!(element instanceof HTMLInputElement ||
          element instanceof HTMLTextAreaElement ||
          element instanceof HTMLSelectElement)) {
      throw new Error("The selected element is not a supported form control");
    }
    if (element.disabled || element.readOnly) {
      throw new Error("The selected form control is disabled or read-only");
    }
    element.focus();
    element.value = message.value;
    element.dispatchEvent(new Event("input", { bubbles: true }));
    element.dispatchEvent(new Event("change", { bubbles: true }));
    return { filled: true, tag_name: element.tagName.toLowerCase() };
  }

  return undefined;
});
