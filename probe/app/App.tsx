// Tab is a shortcut in the first two fields and leads to the next one. The first binds it once, the second again at each change of its text.
import { cleanup, effect, type InputRef, keymap, mount, signal, View } from "nsh";
import { Window } from "nsh/desktop";
import { Input } from "nsh/base";

const say = (what: string) => console.log(`HEARD ${what}`);
const look = { width: 360, height: 40, paddingHorizontal: 8, fontSize: 20, borderWidth: 1, borderColor: "#888888", color: "#000000" } as const;
const fields: { [name: string]: InputRef } = {};
/** What an app does for a change of a field's text, as a list of matches to render: 30 ms. */
const work = () => { for (const end = performance.now() + 30; performance.now() < end; ); };

function Field(props: { name: string; next?: string; again?: boolean }) {
  const { name, next, again } = props;
  const text = signal("");
  const focused = signal(false);
  effect(() => {
    if (!next || !focused()) return;
    if (again) text();
    const go = () => {
      say(`${name} Tab`);
      fields[next].focus();
    };
    cleanup(keymap.bind("tab", go, { when: "always" }));
  });
  return (
    <Input
      ref={(field: InputRef) => (fields[name] = field)}
      value={text()}
      onChange={({ value }) => { say(`${name} text [${value}]`); text.set(value); work(); }}
      onCompositionChange={(e) => say(`${name} composing [${e.text}]`)}
      onFocus={() => { say(`${name} focus`); focused.set(true); }}
      onBlur={() => { say(`${name} blur`); focused.set(false); text.set(""); }}
      style={look}
    />
  );
}

mount(() => (
  <Window id="main" title="Korean" defaultSize={{ width: 400, height: 380 }}>
    {() => (
      <View style={{ flex: 1, backgroundColor: "#ffffff", padding: 20, gap: 20 }}>
        <Field name="once" next="last" />
        <Field name="again" next="last" again />
        <Field name="last" />
      </View>
    )}
  </Window>
));
