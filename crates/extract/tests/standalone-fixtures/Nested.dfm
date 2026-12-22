object MainForm: TMainForm
  object Panel_A: TPanel
    inline Button1: TButton
      OnClick = FirstAction
      Caption = '🚀'
      Items.Strings = (
        'end'
        'OnClick = NotReal')
      Tabs = <
        item
          OnClick = NotReal
        end>
    end
    OnEnter = PanelEnter
  end
  inherited Button1: TButton
    OnClick = SecondAction
  end
end
end
OnEmpty = FileAction
