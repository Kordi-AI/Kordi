import assert from 'node:assert/strict';

import { JSDOM } from 'jsdom';

export function installDom() {
  const dom = new JSDOM('<!doctype html><html><body></body></html>', { pretendToBeVisual: true });
  const elementPrototype = dom.window.HTMLElement.prototype as unknown as Record<string, unknown>;
  elementPrototype.attachEvent = function attachEvent(
    this: HTMLElement,
    name: string,
    listener: EventListener,
  ) {
    this.addEventListener(name.replace(/^on/, ''), listener);
  };
  elementPrototype.detachEvent = function detachEvent(
    this: HTMLElement,
    name: string,
    listener: EventListener,
  ) {
    this.removeEventListener(name.replace(/^on/, ''), listener);
  };
  const target = globalThis as typeof globalThis & Record<string, unknown>;
  const replacements: Record<string, unknown> = {
    window: dom.window,
    document: dom.window.document,
    navigator: dom.window.navigator,
    HTMLElement: dom.window.HTMLElement,
    Element: dom.window.Element,
    Node: dom.window.Node,
    IS_REACT_ACT_ENVIRONMENT: true,
  };
  const previous = new Map(
    Object.keys(replacements).map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)]),
  );
  Object.entries(replacements).forEach(([key, value]) => {
    Object.defineProperty(target, key, { configurable: true, writable: true, value });
  });
  return {
    dom,
    restore() {
      previous.forEach((descriptor, key) => {
        if (descriptor) Object.defineProperty(target, key, descriptor);
        else delete target[key];
      });
      dom.window.close();
    },
  };
}

export function setTextControlValue(
  control: HTMLInputElement | HTMLTextAreaElement,
  value: string,
) {
  const prototype = control instanceof window.HTMLTextAreaElement
    ? window.HTMLTextAreaElement.prototype
    : window.HTMLInputElement.prototype;
  const setter = Object.getOwnPropertyDescriptor(prototype, 'value')?.set;
  assert.ok(setter);
  setter.call(control, value);
  const event = new window.Event('propertychange', { bubbles: true });
  Object.defineProperty(event, 'propertyName', { value: 'value' });
  control.dispatchEvent(event);
}
