Imports AliasX = System.Collections.Generic
Public Module Tasks
    Property Mark As MyApp.Record
    Protected Friend Shared Function Load() As MyApp.Record
        Dim p = New Integer(4) {}
        Dim q = New Record(2) {}
        Return MyBase.Registry.Load()
    End Function
    Private Shared Async Function NextItem() As List(Of Thing)
        Return New List(Of Thing)()
    End Function
    Friend Sub UseIt(data As Thing)
        MyClass.Touch()
        Me.Touch()
        data.Touch()
        Sink(data.Get(1))
    End Sub
End Module
