/** The active wheel group replaces the previous group; Back closes it. */
export class WheelGroupHistory<T> {
 private current:T|null=null;
 select(next:T|null):T|null {this.current=next;return this.current}
 back():T|null {this.current=null;return null}
 clear(){this.current=null}
}
