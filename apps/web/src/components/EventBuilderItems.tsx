import { EventBuilderItemCard } from "./event-builder-items/EventBuilderItemCard";

export type { Item, Option } from "./event-builder-items/types";
import type { EventBuilderItemsProps as Props } from "./event-builder-items/types";

export function EventBuilderItems(props: Props) {
  return (
    <div className="mt-4 flex flex-col gap-4">
      {props.draft.items.map((item, index) => {
        const previousGroup = index > 0 ? (props.draft.items[index - 1]?.group ?? null) : null;
        const showGroupHeader = Boolean(item.group && item.group !== previousGroup);
        return (
          <div key={item.id} className="space-y-2">
            {showGroupHeader && (
              <h2 className="pt-2 text-lg font-heading font-semibold text-mint-dark">
                {item.group}
              </h2>
            )}
            <EventBuilderItemCard item={item} index={index} state={props} />
          </div>
        );
      })}
    </div>
  );
}
