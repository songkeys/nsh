import { mount, signal, Text, View } from "nsh";
import { ContextMenu, MenuItem } from "nsh/base";

const heard = signal("");

function Trigger(props: { id: string; disabled?: boolean }) {
  return (
    <View testID={props.id} disabled={props.disabled} onPress={() => heard.update((h) => `${h} ${props.id}`)} style={{ width: 200, height: 80 }}>
      <Text>{props.id}</Text>
    </View>
  );
}

function App() {
  return (
    <View style={{ flex: 1, gap: 16, paddingTop: 60 }}>
      <Text>{`Heard:${heard()}`}</Text>
      <ContextMenu trigger={<Trigger id="on" />}>
        <MenuItem><Text>Item of on</Text></MenuItem>
      </ContextMenu>
      <ContextMenu trigger={<Trigger id="off" disabled />}>
        <MenuItem><Text>Item of off</Text></MenuItem>
      </ContextMenu>
      <ContextMenu disabled trigger={<Trigger id="menuoff" />}>
        <MenuItem><Text>Item of menuoff</Text></MenuItem>
      </ContextMenu>
    </View>
  );
}

mount(App);
