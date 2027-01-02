import { open, test } from "nsh/test";

for (const platform of ["ios", "android", "macos", "windows"] as const) {
  for (const id of ["on", "off", "menuoff"]) {
    test(`${platform} ${id}`, async () => {
      const app = await open("./App.tsx", { platform });
      if (platform === "ios" || platform === "android") await app.drag(`id:${id}`, { x: 0, y: 0 }, { hold: 900 });
      else await app.rightClick(`id:${id}`);
      await app.wait(300);
      console.log(`case-${platform} ${id}: opens ${app.shows(`text:Item of ${id}`)}, ${app.texts()[0]}`);
    });
  }
}
