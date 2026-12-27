// Pictures to look at closely. Two or three pictures of the same view lie on
// top of each other, with lines between them that can be dragged. And a click on a picture
// opens it large in a window on the page. Without this file, the lines stay
// where they are, and the links lead to the files.

const SWIPE = 48;
const SHOWN = "a.zoom, a.editor-picture, .compare";
const stillPlease = matchMedia("(prefers-reduced-motion: reduce)");

function pictureButton(icon, label, className = "") {
  const button = make("button", { type: "button", className, title: label });
  button.setAttribute("aria-label", label);
  const sign = make("span", { className: `icon ${icon}` });
  sign.setAttribute("aria-hidden", "true");
  button.append(sign);
  return button;
}

// A line follows the mouse or the finger. The slider that lies below it, and
// that nobody sees, does the same for the keyboard and for screen readers.
const LINES = ["--at", "--at-second"];
function compare(box) {
  const lines = [...box.querySelectorAll(".line")];
  const sliders = [...box.querySelectorAll("input")];
  const places = sliders.map((slider) => Number(slider.value));
  let hint = null;
  // A line that meets another one pushes it along.
  const move = (moved, share) => {
    hint?.cancel();
    const at = Math.max(0, Math.min(100, share));
    sliders.forEach((slider, index) => {
      if (index === moved) places[index] = at;
      else places[index] = index < moved ? Math.min(places[index], at) : Math.max(places[index], at);
      box.style.setProperty(LINES[index], `${places[index]}%`);
      slider.value = places[index];
    });
  };
  const shareOf = (event) => {
    const { left, width } = box.getBoundingClientRect();
    return (event.clientX - left) / width * 100;
  };
  // Where two lines lie on each other, the one that can go there.
  const nearest = (share) => {
    const far = places.map((place) => Math.abs(place - share));
    const near = Math.min(...far);
    return share < places[far.indexOf(near)] ? far.indexOf(near) : far.lastIndexOf(near);
  };
  sliders.forEach((slider, index) => slider.addEventListener("input", () => move(index, Number(slider.value))));

  let line = 0;
  const follow = (event) => move(line, shareOf(event));
  let held = null;
  let from = null;
  box.addEventListener("pointerdown", (event) => {
    if (event.button || event.target.closest("button")) return;
    held = event.pointerId;
    from = event;
    line = nearest(shareOf(event));
    // A finger may be about to scroll the page: then nothing should jump.
    if (event.pointerType === "touch") return;
    event.preventDefault();
    box.setPointerCapture(held);
    lines[line].classList.add("held");
    sliders[line].focus({ preventScroll: true, focusVisible: false });
    follow(event);
  });
  box.addEventListener("pointermove", (event) => {
    if (event.pointerId !== held) return;
    const [x, y] = [Math.abs(event.clientX - from.clientX), Math.abs(event.clientY - from.clientY)];
    if (event.pointerType === "touch" && !box.classList.contains("held") && (x < 6 || x < y)) return;
    box.classList.add("held");
    lines[line].classList.add("held");
    follow(event);
  });
  const letGo = (event) => {
    if (event.pointerId !== held) return;
    held = null;
    box.classList.remove("held");
    lines[line].classList.remove("held");
    if (event.type === "pointerup") follow(event);
  };
  box.addEventListener("pointerup", letGo);
  box.addEventListener("pointercancel", letGo);

  // They move once by themselves, to show that they can.
  const watcher = new IntersectionObserver(([{ isIntersecting }]) => {
    if (!isIntersecting) return;
    watcher.disconnect();
    if (stillPlease.matches || sliders.some((slider) => slider.value !== slider.defaultValue)) return;
    const steps = [0, 16, -14, 0].map((by) => Object.fromEntries(places.map((place, index) => [LINES[index], `${place + by}%`])));
    hint = box.animate(steps, { duration: 2200, delay: 300, easing: "ease-in-out" });
  }, { threshold: 0.7 });
  watcher.observe(box);
}

// What stands below a picture in the window.
function captionOf(shown) {
  const own = shown.dataset.caption;
  if (own) return own;
  const text = shown.closest("figure")?.querySelector("figcaption") ?? shown.closest("li, article");
  return (text?.querySelector("h3") ?? (text?.matches("figcaption") ? text : null) ?? shown.querySelector("img")).textContent.trim()
    || shown.querySelector("img").alt;
}

function pictureWindow() {
  const sheet = make("dialog", { className: "viewer" });
  const stage = make("div", { className: "viewer-stage" });
  const caption = make("p", { className: "viewer-caption" });
  caption.setAttribute("aria-live", "polite");
  const close = pictureButton("close", "Close", "viewer-close");
  const size = pictureButton("larger", "Full size", "viewer-size");
  const before = pictureButton("back", "Previous picture", "viewer-before");
  const next = pictureButton("on", "Next picture", "viewer-next");
  sheet.append(stage, caption, before, next, size, close);
  document.body.append(sheet);

  let all = [];
  let at = 0;
  let picture = null;

  // Where the picture is larger than the window, it can be seen in full size.
  const canGrow = () => picture?.matches("img") && picture.naturalWidth > picture.clientWidth * 1.08;
  const showSize = () => {
    const full = stage.classList.contains("full");
    size.hidden = !full && !canGrow();
    picture?.classList.toggle("grows", !size.hidden);
    size.title = full ? "Fit into the window" : "Full size";
    size.setAttribute("aria-label", size.title);
    size.firstChild.className = `icon ${full ? "smaller" : "larger"}`;
  };
  // The place that was clicked stays where it is.
  const grow = (event) => {
    const old = picture.getBoundingClientRect();
    const x = event?.clientX ?? old.left + old.width / 2;
    const y = event?.clientY ?? old.top + old.height / 2;
    const [across, down] = [(x - old.left) / old.width, (y - old.top) / old.height];
    stage.classList.toggle("full");
    const now = picture.getBoundingClientRect();
    stage.scrollBy({ left: now.left + across * now.width - x, top: now.top + down * now.height - y, behavior: "instant" });
    showSize();
  };

  const show = (index) => {
    at = (index + all.length) % all.length;
    const shown = all[at];
    const small = shown.querySelector("img");
    stage.classList.remove("full");
    if (shown.matches(".compare")) {
      picture = shown.cloneNode(true);
      picture.querySelector("button")?.remove();
      picture.querySelectorAll("img").forEach((image) => { image.sizes = "100vw"; image.loading = "eager"; });
      compare(picture);
    } else {
      picture = make("img", { alt: small.alt, width: small.width, height: small.height, draggable: false });
      // The small one that is already here, until the large one has come.
      picture.style.backgroundImage = `url("${small.currentSrc || small.src}")`;
      picture.addEventListener("load", showSize);
      picture.src = shown.href;
    }
    picture.style.setProperty("--wide", small.getAttribute("width"));
    picture.style.setProperty("--high", small.getAttribute("height"));
    stage.replaceChildren(picture);
    caption.textContent = captionOf(shown);
    showSize();
  };
  const step = (by) => { if (all.length > 1) show(at + by); };

  const open = (shown) => {
    // Pictures of parts that are hidden right now are left out.
    all = [...document.querySelectorAll(SHOWN)].filter((one) => one.checkVisibility?.() ?? true);
    before.hidden = next.hidden = all.length < 2;
    sheet.setAttribute("aria-label", "Pictures of this page");
    // The bar for scrolling goes away with the window open, and nothing jumps.
    document.documentElement.style.setProperty("--scrollbar", `${innerWidth - document.documentElement.clientWidth}px`);
    sheet.showModal();
    show(all.indexOf(shown));
    close.focus({ focusVisible: false });
    // So that the Back button of a phone closes the window, not the page.
    history.pushState({ picture: true }, "");
  };
  addEventListener("popstate", () => { if (sheet.open) sheet.close(); });
  sheet.addEventListener("close", () => {
    if (history.state?.picture) history.back();
    const last = all[at];
    stage.replaceChildren();
    const link = last.matches("a") ? last : last.querySelector("button");
    link.focus({ preventScroll: true });
    last.scrollIntoView({ block: "nearest", behavior: "instant" });
  });

  close.addEventListener("click", () => sheet.close());
  size.addEventListener("click", () => grow());
  before.addEventListener("click", () => step(-1));
  next.addEventListener("click", () => step(1));
  sheet.addEventListener("keydown", (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const full = stage.classList.contains("full");
    // On the line of two pictures, the arrows move the line.
    const onLine = event.target.matches("input");
    if (["ArrowLeft", "ArrowRight"].includes(event.key) && !onLine && !full) step(event.key === "ArrowLeft" ? -1 : 1);
    else if (event.key.startsWith("Arrow") && full) {
      const [x, y] = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
      stage.scrollBy({ left: x * 120, top: y * 120, behavior: stillPlease.matches ? "instant" : "smooth" });
    } else if (["+", "-"].includes(event.key) && !size.hidden && (event.key === "-") === full) grow();
    else if (!["PageUp", "PageDown", "Home", "End"].includes(event.key) || onLine) return;
    event.preventDefault();
  });
  // The page behind stays where it is.
  sheet.addEventListener("wheel", (event) => {
    if (!stage.classList.contains("full")) event.preventDefault();
  }, { passive: false });

  // A click beside the picture closes the window, and one on it shows it in
  // full size. There, the mouse drags it around. A finger swipes to the next.
  let from = null;
  stage.addEventListener("pointerdown", (event) => {
    if (event.button) return;
    from = { x: event.clientX, y: event.clientY, left: stage.scrollLeft, top: stage.scrollTop, on: event.target, moved: false };
    if (event.pointerType === "mouse" && stage.classList.contains("full")) stage.setPointerCapture(event.pointerId);
  });
  stage.addEventListener("pointermove", (event) => {
    if (!from) return;
    from.moved ||= Math.hypot(event.clientX - from.x, event.clientY - from.y) > 6;
    if (event.pointerType === "mouse" && stage.classList.contains("full") && from.moved) {
      stage.scrollTo({ left: from.left + from.x - event.clientX, top: from.top + from.y - event.clientY, behavior: "instant" });
    }
  });
  stage.addEventListener("pointercancel", () => { from = null; });
  stage.addEventListener("pointerup", (event) => {
    const start = from;
    from = null;
    if (!start || picture.matches(".compare") && picture.contains(start.on)) return;
    const across = event.clientX - start.x;
    if (event.pointerType !== "mouse" && !stage.classList.contains("full") && Math.abs(across) > SWIPE && Math.abs(across) > Math.abs(event.clientY - start.y)) step(across < 0 ? 1 : -1);
    else if (start.moved) return;
    else if (start.on === stage) sheet.close();
    else if (!size.hidden) grow(event);
  });
  new ResizeObserver(() => { if (sheet.open) showSize(); }).observe(stage);
  return open;
}

const pairs = document.querySelectorAll(".compare");
pairs.forEach(compare);
if (document.querySelector(SHOWN) && window.HTMLDialogElement) {
  let open = null;
  const openPicture = (shown) => { open ??= pictureWindow(); open(shown); };
  for (const box of pairs) {
    const button = pictureButton("full", "Open large", "compare-open");
    button.addEventListener("click", () => openPicture(box));
    box.append(button);
  }
  document.addEventListener("click", (event) => {
    const link = event.target.closest("a.zoom, a.editor-picture");
    if (!link || event.button || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    openPicture(link);
  });
}
