Class Muxer
    Function WriteTags() As Object
        Dim xml = <Tags>
                      <%= From tag In Tags Select <Tag><Name><%= tag.Name %></Name></Tag> %>
                  </Tags>
        Return xml
    End Function

    Sub After()
        Log("still extracted")
    End Sub
End Class
