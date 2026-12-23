// Where the focus is, to be put back once the page is made anew: by the `data-id` of what has it, else by its place.

/** The place of `el` among `all`, a page's parts that take the focus in their order; null where it is none of them. */
export function placeOf(all, el) {
  const at = all.indexOf(el);
  if (at < 0) return null;
  const id = el.dataset.id;
  return { at, id, nth: all.slice(0, at).filter((o) => o.dataset.id === id).length };
}

/** What has that place now; with that one gone, what came in its stead. */
export function placed(all, place) {
  if (!place) return undefined;
  const same = place.id ? all.filter((o) => o.dataset.id === place.id) : [];
  return same[Math.min(place.nth, same.length - 1)] ?? all[Math.min(place.at, all.length - 1)];
}
