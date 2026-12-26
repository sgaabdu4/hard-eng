import { attach } from "./photos.js";

const exhibit = location.pathname.split("/")[2];
const list = document.querySelector(".photos");
const row = list.querySelector("template").content;
const photos = await (await fetch(`/api/exhibits/${exhibit}/photos`)).json();

for (const photo of photos) {
  const item = row.cloneNode(true).querySelector("li");
  item.dataset.photo = photo.id;
  item.querySelector("img").src = photo.url;
  item.querySelector(".caption").textContent = photo.caption;
  list.append(item);
}

attach(list, (order) => fetch(`/api/exhibits/${exhibit}/photos/order`, { method: "PUT", body: JSON.stringify(order) }));
