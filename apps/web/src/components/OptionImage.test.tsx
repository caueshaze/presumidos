import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { OptionImage } from "./OptionImage";

it("shows a placeholder if no image exists or loading fails", () => {
  const view = render(<OptionImage />);
  expect(screen.getByTestId("option-image-placeholder")).toBeTruthy();
  view.rerender(<OptionImage imageUrl="https://example.test/image.webp" />);
  const image = view.container.querySelector("img")!;
  fireEvent.error(image);
  expect(screen.getByTestId("option-image-placeholder")).toBeTruthy();
});
