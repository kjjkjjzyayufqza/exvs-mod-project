import { render, screen, waitFor } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { beforeEach, describe, expect, it, vi } from "vitest"
import ParamEditorView from "./ParamEditorView"

const invokeMock = vi.fn()
const getSettingMock = vi.fn()
const onTypedChangeMock = vi.fn()
const { filePathInputPropsMock } = vi.hoisted(() => ({
  filePathInputPropsMock: vi.fn(),
}))

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (command: string, args: unknown) => invokeMock(command, args),
}))

vi.mock("@tauri-apps/plugin-fs", () => ({
  writeFile: vi.fn(),
}))

vi.mock("sonner", () => ({
  toast: {
    success: vi.fn(),
    error: vi.fn(),
  },
}))

vi.mock("@/store/configStore", () => ({
  useConfigStore: (selector: (state: { getSetting: typeof getSettingMock }) => unknown) =>
    selector({ getSetting: getSettingMock }),
}))

vi.mock("@/components/ui/filePathInput", () => ({
  FilePathInput: ({
    value,
    onChange,
    picker,
  }: {
    value: string
    onChange: (event: { target: { value: string } }) => void
    picker?: { defaultPath?: string }
  }) => {
    filePathInputPropsMock({ value, picker })
    return (
      <input
        aria-label="File"
        value={value}
        onChange={(event) => onChange({ target: { value: event.target.value } })}
      />
    )
  },
}))

vi.mock("@/components/ui/select", () => ({
  Select: ({
    value,
    onValueChange,
    children,
  }: {
    value: string
    onValueChange: (value: string) => void
    children: React.ReactNode
  }) => (
    <select aria-label="Table type" value={value} onChange={(event) => onValueChange(event.target.value)}>
      {children}
    </select>
  ),
  SelectContent: ({ children }: { children: React.ReactNode }) => <>{children}</>,
  SelectItem: ({ value, children }: { value: string; children: React.ReactNode }) => (
    <option value={value}>{children}</option>
  ),
  SelectTrigger: () => null,
  SelectValue: () => null,
}))

vi.mock("./TypedParamDataPanel", () => ({
  TypedParamDataPanel: ({
    fileType,
    data,
    onChange,
  }: {
    fileType: string
    data: { entries: Array<Record<string, unknown>> }
    onChange: (next: { entries: Array<Record<string, unknown>> }) => void
  }) => (
    <div>
      <span data-testid="typed-file-type">{fileType}</span>
      <button
        type="button"
        onClick={() => {
          const next = { ...data, entries: [{ entryId: 1, value: 2 }] }
          onTypedChangeMock(next)
          onChange(next)
        }}
      >
        Make dirty
      </button>
    </div>
  ),
}))

vi.mock("../chrsys-action-table/ChrSysActionTableEditor", () => ({
  ChrSysActionTableEditor: () => <div>Chr sys action table</div>,
}))

describe("ParamEditorView table type changes", () => {
  beforeEach(() => {
    invokeMock.mockReset()
    getSettingMock.mockReset()
    onTypedChangeMock.mockReset()
    filePathInputPropsMock.mockReset()
    getSettingMock.mockResolvedValue("E:\\params\\armsparam.bin")
    invokeMock.mockResolvedValue({
      entries: [{ entryId: 1, value: 1 }],
      entryIds: [1],
      fieldSpecs: [],
    })
  })

  it("opens the exact requested unit file instead of restoring the previous path", async () => {
    const path = "D:/workspace/041cpm/test/speedparam.bin"
    render(<ParamEditorView requestedFile={{ path, kind: "speedparam" }} />)
    await waitFor(() => expect(screen.getByLabelText("File")).toHaveValue(path))
    expect(screen.getByLabelText("Table type")).toHaveValue("speedparam")
    expect(invokeMock).toHaveBeenCalledWith("parse_typed_param_file", { path, paramType: "speedparam" })
    expect(invokeMock).toHaveBeenCalledTimes(1)
  })

  it("caches loaded typed data when switching table types", async () => {
    const user = userEvent.setup()
    const onUnsavedChanges = vi.fn()

    render(<ParamEditorView onUnsavedChanges={onUnsavedChanges} />)

    await waitFor(() => expect(screen.getByRole("button", { name: /^load$/i })).toBeEnabled())
    await user.click(screen.getByRole("button", { name: /^load$/i }))
    await screen.findByText("Make dirty")

    await user.click(screen.getByText("Make dirty"))
    expect(onUnsavedChanges).toHaveBeenLastCalledWith(true)

    await user.selectOptions(screen.getByLabelText("Table type"), "bulletparam")

    expect(screen.queryByText("Discard unsaved changes and switch type?")).not.toBeInTheDocument()
    expect(screen.getByLabelText("Table type")).toHaveValue("bulletparam")
    expect(screen.getByText("Choose a type, set a file path, then Load.")).toBeInTheDocument()
    expect(screen.getByText("Make dirty").closest("[aria-hidden='true']")).not.toBeNull()
    expect(onUnsavedChanges).toHaveBeenLastCalledWith(true)

    await user.selectOptions(screen.getByLabelText("Table type"), "armsparam")

    expect(screen.getByLabelText("Table type")).toHaveValue("armsparam")
    expect(screen.getByText("Make dirty").closest("[aria-hidden='true']")).toBeNull()
    expect(onUnsavedChanges).toHaveBeenLastCalledWith(true)
  })

  it("passes the workspace route root as the file picker default path", async () => {
    render(
      <ParamEditorView
        onUnsavedChanges={() => {}}
        workspaceDefaultPath="E:/workspace/041cpm"
      />,
    )

    await waitFor(() => expect(screen.getByLabelText("File")).toHaveValue("E:\\params\\armsparam.bin"))
    expect(filePathInputPropsMock).toHaveBeenCalledWith(
      expect.objectContaining({
        picker: expect.objectContaining({
          defaultPath: "E:/workspace/041cpm",
        }),
      }),
    )
  })
})
